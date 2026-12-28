// LED and beeper patterns, and the button. Non-blocking, no Arduino dependency.
#pragma once

#include <stdint.h>

namespace backsight {

enum class Signal : uint8_t {
  Starting,
  Watching,
  Possible,
  Following,
  Learning,
  Learned,
  HoldLearn,
  Forgotten,
  Muted,
  Error,
};

struct Step {
  uint16_t ms;
  uint8_t led;  // Brightness, 0 to 255.
  bool beep;
};

struct Pattern {
  const Step* steps;
  uint8_t count;
  uint32_t beepEvery;  // Beeps sound on the first pass, then this often. 0: first pass only.
};

template <uint8_t N>
constexpr Pattern makePattern(const Step (&steps)[N], uint32_t beepEvery) {
  return Pattern{steps, N, beepEvery};
}

inline Pattern patternFor(Signal s) {
  static const Step starting[] = {{60, 90, true}, {440, 90, false}, {500, 0, false}};
  static const Step watching[] = {{30, 25, false}, {9970, 0, false}};
  static const Step possible[] = {{150, 255, true}, {150, 0, false}, {150, 255, true}, {2550, 0, false}};
  static const Step following[] = {{200, 255, true}, {120, 0, false}, {200, 255, true},
                                   {120, 0, false},  {200, 255, true}, {120, 0, false}};
  static const Step learning[] = {{250, 255, false}, {250, 60, false}};
  static const Step learned[] = {{900, 255, true}, {300, 0, false}};
  static const Step holdLearn[] = {{1000, 255, false}};
  static const Step forgotten[] = {{80, 255, true}, {80, 0, false},  {80, 255, true}, {80, 0, false},
                                   {80, 255, true}, {80, 0, false},  {80, 255, true}, {80, 0, false},
                                   {80, 255, true}, {300, 0, false}};
  static const Step muted[] = {{60, 255, true}, {400, 0, false}};
  static const Step error[] = {{100, 255, false}, {100, 0, false},  {100, 255, false}, {100, 0, false},
                               {600, 255, true},  {1000, 0, false}};
  switch (s) {
    case Signal::Starting:  return makePattern(starting, 0);
    case Signal::Watching:  return makePattern(watching, 0);
    case Signal::Possible:  return makePattern(possible, 300000);
    case Signal::Following: return makePattern(following, 60000);
    case Signal::Learning:  return makePattern(learning, 0);
    case Signal::Learned:   return makePattern(learned, 0);
    case Signal::HoldLearn: return makePattern(holdLearn, 0);
    case Signal::Forgotten: return makePattern(forgotten, 0);
    case Signal::Muted:     return makePattern(muted, 0);
    case Signal::Error:     break;
  }
  return makePattern(error, 60000);
}

struct Output {
  uint8_t led;
  bool beep;
};

class SignalPlayer {
 public:
  // The pattern that repeats when nothing else plays. Restarts only on change.
  void setBase(Signal s, uint32_t now) {
    if (started_ && s == base_) return;
    started_ = true;
    base_ = s;
    if (!once_) begin(s, now);
  }

  // Plays a pattern through one time, then returns to the base pattern.
  void playOnce(Signal s, uint32_t now) {
    once_ = true;
    begin(s, now);
  }

  // Silences the base pattern. One-off acknowledgements still sound.
  void setQuiet(bool quiet) { quiet_ = quiet; }

  Output update(uint32_t now) {
    // Bounded, so a long stall cannot spin here.
    for (int i = 0; i < 32 && now - stepStart_ >= pattern_.steps[step_].ms; i++) {
      stepStart_ += pattern_.steps[step_].ms;
      if (++step_ < pattern_.count) continue;
      step_ = 0;
      if (once_) {
        once_ = false;
        begin(base_, now);
        break;
      }
      beepPass_ = pattern_.beepEvery != 0 && now - lastBeepPass_ >= pattern_.beepEvery;
      if (beepPass_) lastBeepPass_ = now;
    }
    if (now - stepStart_ >= pattern_.steps[step_].ms) stepStart_ = now;
    const Step& s = pattern_.steps[step_];
    return Output{s.led, s.beep && beepPass_ && (once_ || !quiet_)};
  }

 private:
  void begin(Signal s, uint32_t now) {
    pattern_ = patternFor(s);
    step_ = 0;
    stepStart_ = now;
    lastBeepPass_ = now;
    beepPass_ = true;
  }

  Pattern pattern_ = patternFor(Signal::Starting);
  Signal base_ = Signal::Starting;
  uint32_t stepStart_ = 0;
  uint32_t lastBeepPass_ = 0;
  uint8_t step_ = 0;
  bool started_ = false;
  bool once_ = false;
  bool quiet_ = false;
  bool beepPass_ = true;
};

enum class Press : uint8_t { None, Short, Learn, Forget };

class Button {
 public:
  static constexpr uint32_t kDebounce = 30;
  static constexpr uint32_t kShortMax = 1000;
  static constexpr uint32_t kLearnHold = 3000;
  static constexpr uint32_t kForgetHold = 10000;

  // Learn fires on release, Forget as soon as ten seconds are up.
  Press update(bool down, uint32_t now) {
    if (down != raw_) {
      raw_ = down;
      changed_ = now;
    }
    if (raw_ != stable_ && now - changed_ >= kDebounce) {
      stable_ = raw_;
      if (stable_) {
        pressed_ = now;
        done_ = false;
      } else if (ready_ && !done_) {
        const uint32_t held = now - pressed_;
        if (held >= kLearnHold) return Press::Learn;
        if (held <= kShortMax) return Press::Short;
      }
    }
    // A button already held at power-on is ignored until it is let go.
    if (!stable_ && !raw_) ready_ = true;
    if (stable_ && ready_ && !done_ && now - pressed_ >= kForgetHold) {
      done_ = true;
      return Press::Forget;
    }
    return Press::None;
  }

  bool armedToLearn(uint32_t now) const {
    return stable_ && ready_ && !done_ && now - pressed_ >= kLearnHold;
  }

 private:
  uint32_t changed_ = 0;
  uint32_t pressed_ = 0;
  bool raw_ = false;
  bool stable_ = false;
  bool ready_ = false;
  bool done_ = false;
};

}  // namespace backsight
