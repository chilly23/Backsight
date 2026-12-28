// Backsight 1.0.0
// Listens for phones, trackers and hotspots that keep turning up as the wearer
// moves, and says so with one LED and one beeper. It never transmits.

#include "config.h"
#include "frames.h"
#include "radio.h"
#include "signals.h"
#include "tracker.h"
#include "trust_store.h"

using namespace backsight;

static Salt salt;
static FrameParser parser(salt);
static Tracker tracker;
static TrustStore store;
static Radio radio;
static SignalPlayer player;
static Button button;

static bool failed = false;
static uint32_t failedAt = 0;
static bool learningBefore = false;

constexpr uint32_t kRestartAfter = 60 * kSecond;

static void beginOutputs() {
  ledcAttach(PIN_LED, 5000, 8);
  ledcWrite(PIN_LED, LED_ACTIVE_LOW ? 255 : 0);
#if BUZZER_ACTIVE
  digitalWrite(PIN_BUZZER, BUZZER_ACTIVE_LOW ? HIGH : LOW);
  pinMode(PIN_BUZZER, OUTPUT);
#else
  ledcAttach(PIN_BUZZER, BUZZER_TONE_HZ, 10);
  ledcWrite(PIN_BUZZER, BUZZER_ACTIVE_LOW ? 1024 : 0);
#endif
}

static void drive(const Output& out) {
  static Output last = {0, false};
  if (out.led != last.led) ledcWrite(PIN_LED, LED_ACTIVE_LOW ? 255 - out.led : out.led);
  if (out.beep != last.beep) {
#if BUZZER_ACTIVE
    digitalWrite(PIN_BUZZER, out.beep != (BUZZER_ACTIVE_LOW == 1) ? HIGH : LOW);
#else
    ledcWrite(PIN_BUZZER, out.beep ? 512 : (BUZZER_ACTIVE_LOW ? 1024 : 0));
#endif
  }
  last = out;
}

// Without a radio there is nothing to do but say so and restart.
static void failRadio() {
  if (!failed) failedAt = millis();
  failed = true;
#if BACKSIGHT_DEBUG
  Serial.println("error: radio");
#endif
}

// Detection still works without flash; only learned devices are at risk.
static void warnStorage(uint32_t now) {
  player.playOnce(Signal::Error, now);
#if BACKSIGHT_DEBUG
  Serial.println("error: storage");
#endif
}

static void feed(const SightingList& list, uint32_t now) {
  for (int i = 0; i < list.count; i++) {
    tracker.heard(list.items[i], now);
#if BACKSIGHT_DEBUG
    const Device* d = tracker.find(list.items[i].key);
    if (d != nullptr && d->level != Level::None) {
      Serial.printf("match %08lx kind %u level %u rssi %d\n",
                    static_cast<unsigned long>(d->key & 0xffffffff), static_cast<unsigned>(d->kind),
                    static_cast<unsigned>(d->level), list.items[i].rssi);
    }
#endif
  }
}

static void drainRadio(uint32_t now) {
  static ShortFrame frame;
  static ProbeFrame probe;
  // Bounded, so a flood cannot starve the button and the beeper.
  for (int i = 0; i < 64 && radio.next(frame); i++) {
    SightingList list;
    if (frame.source == Source::Bluetooth) {
      parser.hci(frame.data, frame.len, list);
    } else {
      parser.wifi(frame.data, frame.len, true, frame.rssi, list);
    }
    feed(list, now);
  }
  for (int i = 0; i < 16 && radio.next(probe); i++) {
    SightingList list;
    parser.wifi(probe.data, probe.len, probe.truncated, probe.rssi, list);
    feed(list, now);
  }
}

static void handleButton(uint32_t now) {
  switch (button.update(digitalRead(PIN_BUTTON) == LOW, now)) {
    case Press::Short:
      if (tracker.muteCurrent(now)) player.playOnce(Signal::Muted, now);
      break;
    case Press::Learn:
      tracker.learnNearby(now);
      break;
    case Press::Forget:
      tracker.forgetAll();
      learningBefore = false;
      if (store.renew(salt)) {
        player.playOnce(Signal::Forgotten, now);
      } else {
        warnStorage(now);
      }
      parser.setSalt(salt);
      break;
    case Press::None:
      break;
  }
}

static void showState(uint32_t now) {
  const Status status = tracker.status(now);
  if (learningBefore && !status.learning) {
    // Silence here means nothing new was close enough to learn.
    if (tracker.takeTrustChanged()) {
      if (store.save(tracker)) {
        player.playOnce(Signal::Learned, now);
      } else {
        warnStorage(now);
      }
    }
  }
  learningBefore = status.learning;

  Signal signal = Signal::Watching;
  if (failed) {
    signal = Signal::Error;
  } else if (button.armedToLearn(now)) {
    signal = Signal::HoldLearn;
  } else if (status.learning) {
    signal = Signal::Learning;
  } else if (status.level == Level::Following) {
    signal = Signal::Following;
  } else if (status.level == Level::Possible) {
    signal = Signal::Possible;
  } else if (!status.placed) {
    signal = Signal::Starting;
  }
  player.setQuiet(status.muted && !failed);
  player.setBase(signal, now);
}

void setup() {
#if BACKSIGHT_DEBUG
  Serial.begin(115200);
#endif
  pinMode(PIN_BUTTON, INPUT_PULLUP);
  beginOutputs();
  if (!radio.begin()) failRadio();
  const bool loaded = store.load(salt, tracker);
  parser.setSalt(salt);
  player.setBase(Signal::Starting, millis());
  if (!loaded) warnStorage(millis());
  enableLoopWDT();
}

void loop() {
  const uint32_t now = millis();
  if (!failed) {
    radio.hop(now);
    if (!radio.healthy()) failRadio();
    drainRadio(now);
    tracker.tick(now);
  }
  handleButton(now);
  showState(now);
  drive(player.update(now));

  if (failed && millis() - failedAt > kRestartAfter) ESP.restart();
  delay(4);
}
