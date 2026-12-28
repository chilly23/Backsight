// Host tests for the parts of the firmware that do not touch hardware.
#include <cstdio>
#include <cstdlib>
#include <functional>
#include <random>
#include <vector>

#ifdef _WIN32
#define NOMINMAX
#include <windows.h>
#else
#include <sys/mman.h>
#endif

#include "../backsight/frames.h"
#include "../backsight/signals.h"
#include "../backsight/tracker.h"

using namespace backsight;

static int checks = 0;
static int failures = 0;
#define CHECK(cond)                                              \
  do {                                                           \
    checks++;                                                    \
    if (!(cond)) {                                               \
      failures++;                                                \
      std::printf("  FAILED line %d: %s\n", __LINE__, #cond);    \
    }                                                            \
  } while (0)

using Bytes = std::vector<uint8_t>;

static Salt testSalt() {
  Salt s;
  for (int i = 0; i < 16; i++) s.bytes[i] = static_cast<uint8_t>(i);
  return s;
}
static const FrameParser parser(testSalt());

static Bytes header(uint8_t fc0, uint8_t fc1, const Bytes& sender) {
  Bytes f(24, 0);
  f[0] = fc0;
  f[1] = fc1;
  for (int i = 0; i < 6; i++) {
    f[4 + i] = 0xff;
    f[10 + i] = sender[i];
    f[16 + i] = sender[i];
  }
  return f;
}
static void element(Bytes& f, uint8_t id, const Bytes& body) {
  f.push_back(id);
  f.push_back(static_cast<uint8_t>(body.size()));
  f.insert(f.end(), body.begin(), body.end());
}
static Bytes text(const char* s) {
  Bytes b;
  while (*s) b.push_back(static_cast<uint8_t>(*s++));
  return b;
}
static Bytes probe(const Bytes& mac, const char* ssid, uint8_t channel, uint8_t model = 0, uint8_t counter = 0) {
  Bytes f = header(0x40, 0, mac);
  element(f, 0, text(ssid));
  element(f, 1, {0x02, 0x04, 0x0b, 0x16});
  element(f, 50, {0x0c, 0x12, 0x18, 0x24});
  element(f, 3, {channel});
  element(f, 45, Bytes(26, model));
  element(f, 221, {0x00, 0x17, 0xf2, 0x0a, counter, 0x01});
  return f;
}
// Places the frame right against an unreadable page, so reading even one byte
// past the end crashes the test.
static const uint8_t* guarded(const Bytes& f) {
  constexpr size_t half = 65536;
  static uint8_t* const base = [] {
#ifdef _WIN32
    auto* p = static_cast<uint8_t*>(VirtualAlloc(nullptr, 2 * half, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE));
    DWORD old;
    if (p == nullptr || !VirtualProtect(p + half, half, PAGE_NOACCESS, &old)) std::abort();
#else
    void* m = mmap(nullptr, 2 * half, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    auto* p = static_cast<uint8_t*>(m);
    if (m == MAP_FAILED || mprotect(p + half, half, PROT_NONE) != 0) std::abort();
#endif
    return p;
  }();
  uint8_t* start = base + half - f.size();
  if (!f.empty()) memcpy(start, f.data(), f.size());
  return start;
}
static SightingList parse(const Bytes& f, bool truncated = false, int8_t rssi = -50) {
  SightingList out;
  parser.wifi(guarded(f), f.size(), truncated, rssi, out);
  return out;
}
static SightingList parseHci(const Bytes& f) {
  SightingList out;
  parser.hci(guarded(f), f.size(), out);
  return out;
}

static void sipHashVectors() {
  // Reference vectors from the SipHash authors, message 00 01 02 ...
  SipHash empty(testSalt());
  CHECK(empty.finish() == 0x726fdb47dd0e0e31ULL);
  SipHash fifteen(testSalt());
  for (uint8_t i = 0; i < 15; i++) fifteen.add(i);
  CHECK(fifteen.finish() == 0xa129ca6149be45e5ULL);
}

static void probeParsing() {
  const Bytes a = {0x02, 1, 2, 3, 4, 5}, b = {0x06, 9, 8, 7, 6, 5}, real = {0x00, 1, 2, 3, 4, 5};
  const auto one = parse(probe(a, "", 1));
  const auto two = parse(probe(b, "", 11, 0, 77));
  CHECK(one.count == 1 && one.items[0].kind == Kind::Fingerprint);
  CHECK(two.count == 1 && one.items[0].key == two.items[0].key);
  CHECK(one.items[0].sender != two.items[0].sender);
  CHECK(parse(probe(a, "", 1, 9)).items[0].key != one.items[0].key);

  const auto named = parse(probe(a, "home", 1));
  CHECK(named.count == 2 && named.items[0].key == one.items[0].key);
  CHECK(named.items[1].kind == Kind::NamedProbe);
  CHECK(named.items[1].key != parse(probe(a, "work", 1)).items[1].key);

  const auto global = parse(probe(real, "home", 1));
  CHECK(global.count == 1 && global.items[0].kind == Kind::Address);
  CHECK(parse(header(0x08, 0x01, real)).items[0].key == global.items[0].key);
  CHECK(parse(header(0x08, 0x02, real)).count == 0);  // From the access point.
  CHECK(parse(header(0x40, 0, a)).count == 0);        // Nothing to fingerprint.
  CHECK(parse(header(0x40, 0, {0xff, 1, 2, 3, 4, 5})).count == 0);
  CHECK(parse(header(0x40, 0, {0, 0, 0, 0, 0, 0})).count == 0);

  const auto ap1 = parse(header(0x80, 0, {0x00, 1, 2, 3, 4, 0x10}));
  const auto ap2 = parse(header(0x80, 0, {0x02, 1, 2, 3, 4, 0x13}));
  CHECK(ap1.count == 1 && ap1.items[0].kind == Kind::AccessPoint);
  CHECK(ap1.items[0].key == ap2.items[0].key);
}

static void malformedFrames() {
  const Bytes mac = {0x02, 1, 2, 3, 4, 5};
  const Bytes good = probe(mac, "home", 1);
  CHECK(parse({}).count == 0);
  for (size_t n = 0; n < good.size(); n++) {
    const Bytes cut(good.begin(), good.begin() + n);
    parse(cut, true);
    if (n < 24) CHECK(parse(cut).count == 0);
  }
  Bytes overrun = good;
  overrun.push_back(221);
  overrun.push_back(200);
  CHECK(parse(overrun).count == 0);
  CHECK(parse(overrun, true).count == 2);
  Bytes longName = header(0x40, 0, mac);
  element(longName, 0, Bytes(33, 'x'));
  CHECK(parse(longName).count == 0);

  std::mt19937 rng(1);
  bool sane = true;
  for (int i = 0; i < 300000; i++) {
    Bytes f(rng() % 330);
    for (auto& x : f) x = static_cast<uint8_t>(rng());
    if (!f.empty()) f[0] = (i % 3 == 0) ? 0x40 : (i % 3 == 1 ? 0x80 : 0x08);
    sane &= parse(f, i & 1).count <= 2;
    Bytes m = good;
    m[rng() % m.size()] = static_cast<uint8_t>(rng());
    sane &= parse(m).count <= 2;
    Bytes h(rng() % 60);
    for (auto& x : h) x = static_cast<uint8_t>(rng());
    if (h.size() > 5) {
      h[0] = 4; h[1] = 0x3e; h[2] = static_cast<uint8_t>(h.size() - 3); h[3] = 2;
    }
    sane &= parseHci(h).count <= kMaxSightingsPerFrame;
  }
  CHECK(sane);
}

static void bluetoothReports() {
  Bytes r = {4, 0x3e, 0, 2, 1, 0, 1, 1, 2, 3, 4, 5, 0xc6, 3, 2, 1, 6, 0xc4};
  r[2] = static_cast<uint8_t>(r.size() - 3);
  const auto random = parseHci(r);
  CHECK(random.count == 1 && random.items[0].kind == Kind::BleRandom && random.items[0].rssi == -60);
  r[6] = 0;
  CHECK(parseHci(r).items[0].kind == Kind::Address);
  Bytes bad = r;
  bad[13] = 30;
  CHECK(parseHci(bad).count == 0);
  bad = r;
  bad[4] = 255;
  CHECK(parseHci(bad).count == 1);
  bad = r;
  bad[2]++;
  CHECK(parseHci(bad).count == 0);
}

// A walk through the world, one second at a time.
struct World {
  Tracker t;
  uint32_t now;
  std::mt19937 rng{7};
  explicit World(uint32_t start = 1000) : now(start) {}

  static uint64_t ap(int place, int i) { return 0xA000000000000000ULL + place * 1000ULL + i; }
  void beacon(uint64_t key, int8_t rssi = -70) { t.heard({key, 0, Kind::AccessPoint, rssi}, now); }
  void see(uint64_t key, Kind kind = Kind::Address, int8_t rssi = -60, uint32_t sender = 1) {
    t.heard({key, sender, kind, rssi}, now);
  }
  void stay(int place, int seconds, const std::function<void(int)>& each = nullptr, int aps = 8) {
    for (int s = 0; s < seconds; s++) {
      // Each network is missed often, as when hopping channels.
      for (int i = 0; i < aps; i++) {
        if (rng() % 5 == 0) beacon(ap(place, i));
      }
      if (each) each(s);
      t.tick(now);
      now += 1000;
    }
  }
  Level level() const { return t.status(now).level; }
};

static void stationaryNeverAlarms() {
  World w;
  bool quiet = true;
  for (int hour = 0; hour < 12; hour++) {
    w.stay(1, 3600, [&](int s) {
      if (s % 20 == 0) {
        w.see(1);
        w.see(2, Kind::BleRandom);
        w.see(3, Kind::Fingerprint);
      }
      // A passer-by network now and then.
      if (s % 7 == 0) w.beacon(World::ap(500 + hour, static_cast<int>(w.rng() % 3)), -84);
      quiet &= w.level() == Level::None;
    });
  }
  CHECK(quiet);
  CHECK(w.t.placeCount() == 1);
}

static void followerAlarms() {
  World w;
  Level reached[8] = {};
  for (int p = 0; p < 6; p++) {
    w.stay(p, 420, [&](int s) { if (s % 45 == 0) w.see(42); });
    reached[p] = w.level();
  }
  CHECK(w.t.currentPlace() == 5);
  CHECK(reached[0] == Level::None && reached[1] == Level::None);
  CHECK(reached[2] == Level::Possible);
  CHECK(reached[3] == Level::Following || reached[4] == Level::Following);
  CHECK(reached[5] == Level::Following);
  w.stay(6, 400);
  CHECK(w.level() == Level::None);  // Gone, so the alarm ends.
  w.see(42);
  CHECK(w.level() == Level::Following);  // Back, and still remembered.
}

static void tooFastOrTooFar() {
  World fast;
  for (int p = 0; p < 4; p++) fast.stay(p, 150, [&](int s) { if (s % 10 == 0) fast.see(42); });
  CHECK(fast.t.placeCount() == 4);
  CHECK(fast.level() == Level::None);  // Several places but too few minutes.

  World distant;
  for (int p = 0; p < 6; p++) distant.stay(p, 420, [&](int s) { if (s % 10 == 0) distant.see(42, Kind::Address, -90); });
  CHECK(distant.level() == Level::None);
}

static void goingBackAndForth() {
  World w;
  for (int i = 0; i < 10; i++) w.stay(i % 2, 420, [&](int s) { if (s % 30 == 0) w.see(42); });
  CHECK(w.t.placeCount() == 2);
  CHECK(w.level() == Level::None);
}

static void staticNeighbourIsNotAFollower() {
  // Heard for hours at home, then for a few minutes on the way out.
  World w;
  w.stay(0, 7200, [&](int s) { if (s % 30 == 0) w.see(42); });
  w.stay(1, 180, [&](int s) { if (s % 10 == 0) w.see(42); });
  w.stay(2, 180, [&](int s) { if (s % 10 == 0) w.see(42); });
  CHECK(w.t.placeCount() == 3);
  CHECK(w.level() == Level::None);
  w.stay(3, 600);
  CHECK(w.level() == Level::None);
  CHECK(w.t.find(42)->leftFirst > 7100u * 1000u);  // Hours at home do not count.
}

static void slowWalk() {
  // One network fades out and one appears every minute; there is no clear border.
  World w;
  for (int minute = 0; minute < 40; minute++) {
    for (int s = 0; s < 60; s++) {
      for (int i = 0; i < 6; i++) if (w.rng() % 4 == 0) w.beacon(World::ap(9, minute + i));
      if (s == 0) w.see(42);
      w.t.tick(w.now);
      w.now += 1000;
    }
  }
  CHECK(w.t.placeCount() >= 5);
  CHECK(w.level() == Level::Following);
}

static void hotspotTravels() {
  World w;
  const uint64_t hotspot = 777;
  for (int p = 0; p < 6; p++) {
    w.stay(p, 420, [&](int s) { if (s % 4 == 0) w.beacon(hotspot, -45); }, 4);
  }
  CHECK(w.t.placeCount() == 6);
  CHECK(w.t.find(hotspot)->level == Level::Following);
  bool othersQuiet = true;
  for (int i = 0; i < 4; i++) othersQuiet &= w.t.find(World::ap(5, i))->level == Level::None;
  CHECK(othersQuiet);
}

static void rotatingBluetooth() {
  World w;
  int id = 0;
  bool quiet = true;
  for (int p = 0; p < 14; p++) {
    w.stay(p, 300, [&](int s) {
      if ((p * 300 + s) % 900 == 0) id++;
      if (s % 5 == 0) w.see(9000 + id, Kind::BleRandom, -40);
      quiet &= w.level() == Level::None;
    });
  }
  CHECK(quiet);
  World fixed;
  for (int p = 0; p < 8; p++) fixed.stay(p, 420, [&](int s) { if (s % 60 == 0) fixed.see(5, Kind::BleRandom); });
  CHECK(fixed.level() == Level::Following);
}

static void fingerprintNeedsMore() {
  World w;
  Level at4 = Level::None;
  for (int p = 0; p < 12; p++) {
    w.stay(p, 420, [&](int s) { if (s % 60 == 0) w.see(8, Kind::Fingerprint, -60, w.rng()); });
    if (p == 4) at4 = w.level();
  }
  CHECK(at4 == Level::None);
  CHECK(w.level() == Level::Following);

  // A popular model: several phones share the fingerprint everywhere.
  World crowd;
  for (int p = 0; p < 12; p++) {
    crowd.stay(p, 420, [&](int s) { if (s % 3 == 0) crowd.see(8, Kind::Fingerprint, -60, crowd.rng()); });
  }
  CHECK(crowd.level() == Level::None);

  // The same model in only some of the places.
  World some;
  for (int p = 0; p < 16; p++) {
    some.stay(p, 420, [&](int s) { if (p % 2 == 0 && s % 60 == 0) some.see(8, Kind::Fingerprint, -60, some.rng()); });
  }
  CHECK(some.level() == Level::None);
}

static void surviveClockRollover() {
  World w(0xffffffffu - 15 * 60 * 1000);
  for (int p = 0; p < 6; p++) w.stay(p, 420, [&](int s) { if (s % 45 == 0) w.see(42); });
  CHECK(w.now < 0x80000000u);
  CHECK(w.level() == Level::Following);
  CHECK(w.t.placeCount() == 6);
}

static void floodKeepsSuspect() {
  World w;
  for (int p = 0; p < 6; p++) {
    w.stay(p, 420, [&](int s) {
      if (s % 45 == 0) w.see(42);
      if (p < 2) return;
      for (int i = 0; i < 400; i++) {
        w.see((static_cast<uint64_t>(w.rng()) << 32) | w.rng() | 1, static_cast<Kind>(i % 4), -30, w.rng());
      }
    });
  }
  CHECK(w.t.deviceCount() <= kMaxDevices);
  CHECK(w.t.find(42) != nullptr);
  CHECK(w.level() == Level::Following);
}

static void fullTableKeepsSuspects() {
  World w;
  // Trust the networks themselves, so that suspects fill every slot.
  std::vector<uint64_t> networks;
  for (int i = 0; i < 16; i++) networks.push_back(World::ap(i / 8, i % 8));
  w.t.setTrusted(networks.data(), 16);
  const auto everyone = [&](int s) {
    if (s % 60 == 0) for (uint64_t i = 1; i <= kMaxDevices; i++) w.see(i);
  };
  w.stay(0, 300, everyone);
  w.stay(1, 300, everyone);
  for (uint64_t i = 0; i < 1000; i++) w.see(100000 + i);
  bool kept = true;
  for (uint64_t i = 1; i <= kMaxDevices; i++) kept &= w.t.find(i) != nullptr;
  CHECK(kept);
  CHECK(w.t.find(100999) == nullptr);
}

static void fakeNetworksAtHome() {
  World w;
  w.stay(0, 300);
  bool quiet = true;
  w.stay(0, 3600, [&](int s) {
    if (s % 20 == 0) w.see(1);
    // Fifty made-up networks, replaced every two minutes.
    for (int i = 0; i < 50; i++) if (w.rng() % 5 == 0) w.beacon(World::ap(1000 + s / 120, i), -40);
    quiet &= w.level() == Level::None;
  });
  CHECK(w.t.placeCount() == 1);
  CHECK(quiet);
}

static void learningAndMuting() {
  World w;
  const auto both = [&](int s) { if (s % 20 == 0) { w.see(42, Kind::Address, -40); w.see(43, Kind::Address, -75); } };
  for (int p = 0; p < 6; p++) w.stay(p, 420, both);
  CHECK(w.t.muteCurrent(w.now));
  CHECK(w.t.status(w.now).muted);
  w.stay(5, 300, both);
  CHECK(w.t.status(w.now).muted && w.level() == Level::Following);
  w.stay(5, 320, both);
  CHECK(!w.t.status(w.now).muted);

  w.t.learnNearby(w.now);
  CHECK(w.t.status(w.now).learning);
  w.see(44, Kind::Fingerprint, -40);  // Close, during the learning window.
  w.stay(5, 40);
  CHECK(!w.t.status(w.now).learning);
  CHECK(w.t.isTrusted(42) && w.t.isTrusted(44) && !w.t.isTrusted(43));
  CHECK(w.t.takeTrustChanged() && !w.t.takeTrustChanged());
  w.see(42, Kind::Address, -40);
  CHECK(w.t.find(42) == nullptr);
  w.see(43, Kind::Address, -75);
  CHECK(w.level() == Level::Following);

  Tracker restored;
  restored.setTrusted(w.t.trusted(), w.t.trustedCount());
  CHECK(restored.isTrusted(42) && !restored.isTrusted(43));

  w.t.forgetAll();
  CHECK(!w.t.isTrusted(42) && w.t.deviceCount() == 0 && w.level() == Level::None);

  // A new follower is heard even while an old alarm is muted.
  World n;
  for (int p = 0; p < 8; p++) {
    n.stay(p, 420, [&](int s) { if (s % 30 == 0) { n.see(1); if (p >= 3) n.see(2); } });
    if (p == 5) n.t.muteCurrent(n.now);
    if (p == 6) CHECK(!n.t.status(n.now).muted);
  }
}

static void trustedListFull() {
  World w;
  w.t.learnNearby(w.now);
  for (uint64_t i = 1; i <= 80; i++) w.see(i, Kind::Address, -30);
  CHECK(w.t.trustedCount() == kMaxTrusted);
  CHECK(w.t.isTrusted(80) && !w.t.isTrusted(1));
}

static void manyPlaces() {
  World w;
  for (int p = 0; p < 50; p++) w.stay(p, 240, [&](int s) { if (s % 30 == 0) w.see(42); });
  CHECK(w.t.placeCount() == kMaxPlaces);
  CHECK(w.level() == Level::Following);
}

static void buttonPresses() {
  const auto hold = [](Button& b, uint32_t& now, uint32_t ms) {
    int counts[4] = {};
    for (uint32_t i = 0; i < ms; i += 5, now += 5) counts[static_cast<int>(b.update(true, now))]++;
    for (uint32_t i = 0; i < 200; i += 5, now += 5) counts[static_cast<int>(b.update(false, now))]++;
    const int total = counts[1] + counts[2] + counts[3];
    if (total == 0) return Press::None;
    if (total > 1) return static_cast<Press>(99);
    return counts[1] ? Press::Short : (counts[2] ? Press::Learn : Press::Forget);
  };
  Button b;
  uint32_t now = 0xffffffffu - 20000;  // Crosses the rollover.
  CHECK(hold(b, now, 12000) == Press::None);  // Held since power-on.
  CHECK(hold(b, now, 200) == Press::Short);
  CHECK(hold(b, now, 10) == Press::None);
  CHECK(hold(b, now, 2000) == Press::None);
  CHECK(hold(b, now, 4000) == Press::Learn);
  CHECK(hold(b, now, 15000) == Press::Forget);
  CHECK(hold(b, now, 300) == Press::Short);
}

static void signalPatterns() {
  SignalPlayer p;
  uint32_t now = 0xffffffffu - 30000;
  const auto run = [&](uint32_t ms) {
    int beeps = 0;
    bool was = false;
    for (uint32_t i = 0; i < ms; i++, now++) {
      const Output o = p.update(now);
      if (o.beep && !was) beeps++;
      was = o.beep;
    }
    return beeps;
  };
  p.setBase(Signal::Watching, now);
  CHECK(run(30000) == 0);
  p.setBase(Signal::Following, now);
  CHECK(run(50000) == 3);
  CHECK(run(20000) == 3);
  p.setQuiet(true);
  CHECK(run(120000) == 0);
  p.playOnce(Signal::Muted, now);
  CHECK(run(1000) == 1);
  p.setQuiet(false);
  p.setBase(Signal::Possible, now);
  CHECK(run(200000) == 2);
  now += 3600000;  // A stall must not hang or misbehave.
  p.update(now);
  p.setBase(Signal::Watching, now);
  CHECK(run(20000) == 0);
}

int main() {
  const struct { const char* name; void (*run)(); } tests[] = {
      {"siphash vectors", sipHashVectors},
      {"probe parsing", probeParsing},
      {"malformed frames", malformedFrames},
      {"bluetooth reports", bluetoothReports},
      {"stationary never alarms", stationaryNeverAlarms},
      {"follower alarms", followerAlarms},
      {"too fast or too far", tooFastOrTooFar},
      {"going back and forth", goingBackAndForth},
      {"static neighbour", staticNeighbourIsNotAFollower},
      {"slow walk", slowWalk},
      {"hotspot travels", hotspotTravels},
      {"rotating bluetooth", rotatingBluetooth},
      {"fingerprint needs more", fingerprintNeedsMore},
      {"clock rollover", surviveClockRollover},
      {"flood keeps suspect", floodKeepsSuspect},
      {"full table keeps suspects", fullTableKeepsSuspects},
      {"fake networks at home", fakeNetworksAtHome},
      {"learning and muting", learningAndMuting},
      {"trusted list full", trustedListFull},
      {"many places", manyPlaces},
      {"button presses", buttonPresses},
      {"signal patterns", signalPatterns},
  };
  for (const auto& t : tests) {
    const int before = failures;
    t.run();
    std::printf("%s  %s\n", failures == before ? "ok  " : "FAIL", t.name);
  }
  std::printf("%d tests, %d checks, %d failed\n", static_cast<int>(sizeof(tests) / sizeof(tests[0])), checks, failures);
  return failures == 0 ? 0 : 1;
}
