// Decides whether something is following the wearer.
//
// Without GPS, movement is judged from the Wi-Fi networks around: when most of
// them are new, the wearer is in a new place. A device is suspicious when it is
// heard in several distinct places over enough minutes.
//
// Pure C++ with fixed memory. All times are millis() values and are only ever
// compared by subtraction, so the 49-day rollover is harmless.
#pragma once

#include <string.h>

#include "frames.h"
#include "tuning.h"

namespace backsight {

enum class Level : uint8_t { None, Possible, Following };

struct Status {
  Level level = Level::None;
  bool muted = false;
  bool placed = false;    // Enough networks around to judge movement.
  bool learning = false;
};

struct Device {
  uint64_t key;
  uint32_t first;
  uint32_t last;
  uint32_t lastNear;    // Last time heard at arm's length.
  uint32_t leftFirst;   // Last heard before a second place was credited.
  uint32_t mutedAt;
  uint32_t places;      // Bit per place where it was heard clearly.
  uint32_t crowded;     // Bit per place where several phones shared this fingerprint.
  uint32_t senders[kCrowdSenders - 1];
  uint32_t windowStart;
  Kind kind;
  Level level;
  uint8_t senderCount;
  bool used : 1;
  bool wasNear : 1;
  bool muted : 1;
};

class Tracker {
 public:
  Tracker() { reset(); }

  // Forgets everything seen. Trusted devices are kept.
  void reset() {
    memset(devices_, 0, sizeof(devices_));
    memset(landmarks_, 0, sizeof(landmarks_));
    memset(places_, 0, sizeof(places_));
    current_ = -1;
    differentChecks_ = 0;
    learning_ = false;
    checkedOnce_ = false;
  }

  void setTrusted(const uint64_t* keys, int count) {
    trustedCount_ = count < 0 ? 0 : (count > kMaxTrusted ? kMaxTrusted : count);
    trustedNext_ = trustedCount_ % kMaxTrusted;
    if (trustedCount_ > 0) memcpy(trusted_, keys, trustedCount_ * sizeof(uint64_t));
    trustChanged_ = false;
  }

  const uint64_t* trusted() const { return trusted_; }
  int trustedCount() const { return trustedCount_; }

  // True once after the trusted list changed and needs saving.
  bool takeTrustChanged() {
    const bool changed = trustChanged_;
    trustChanged_ = false;
    return changed;
  }

  void heard(const Sighting& s, uint32_t now) {
    if (s.kind == Kind::AccessPoint) hearLandmark(s, now);
    if (isTrusted(s.key)) return;

    Device* d = findDevice(s.key);
    if (d == nullptr) {
      d = claimDevice(now);
      if (d == nullptr) return;
      memset(d, 0, sizeof(*d));
      d->used = true;
      d->key = s.key;
      d->kind = s.kind;
      d->first = d->leftFirst = d->windowStart = now;
    }
    d->last = now;
    if (s.rssi >= kLearnMinRssi) {
      d->lastNear = now;
      d->wasNear = true;
      if (learning_) {
        trust(*d);
        return;
      }
    }
    if (s.kind == Kind::Fingerprint) noteSender(*d, s.sender, now);
    if (s.rssi >= rule(*d).minRssi) credit(*d, now);
    const Level level = judge(*d, now);
    if (d->level == Level::Possible && level == Level::Following) d->muted = false;
    d->level = level;
  }

  // Call often; does its own pacing.
  void tick(uint32_t now) {
    if (learning_ && now - learnStart_ >= kLearnAfter) learning_ = false;
    if (checkedOnce_ && now - lastCheck_ < kPlaceCheckEvery) return;
    checkedOnce_ = true;
    lastCheck_ = now;
    expire(now);
    checkPlace(now);
  }

  Status status(uint32_t now) const {
    Status s;
    s.placed = current_ >= 0;
    s.learning = learning_;
    s.muted = true;
    for (const Device& d : devices_) {
      if (!alarming(d, now)) continue;
      // An unmuted device always outranks a muted one.
      if (s.muted == d.muted ? d.level > s.level : s.muted) {
        s.level = d.level;
        s.muted = d.muted;
      }
    }
    if (s.level == Level::None) s.muted = false;
    return s;
  }

  // Silences what is alarming now. A new follower still sounds.
  bool muteCurrent(uint32_t now) {
    bool any = false;
    for (Device& d : devices_) {
      if (!alarming(d, now)) continue;
      d.muted = true;
      d.mutedAt = now;
      any = true;
    }
    return any;
  }

  // Trusts everything close now, and anything close during the next kLearnAfter.
  void learnNearby(uint32_t now) {
    learning_ = true;
    learnStart_ = now;
    for (Device& d : devices_) {
      if (d.used && d.wasNear && now - d.lastNear <= kLearnBefore) trust(d);
    }
  }

  void forgetAll() {
    reset();
    memset(trusted_, 0, sizeof(trusted_));
    trustedCount_ = 0;
    trustedNext_ = 0;
    trustChanged_ = false;
  }

  bool isTrusted(uint64_t key) const {
    for (int i = 0; i < trustedCount_; i++) {
      if (trusted_[i] == key) return true;
    }
    return false;
  }

  const Device* find(uint64_t key) const {
    return const_cast<Tracker*>(this)->findDevice(key);
  }
  int currentPlace() const { return current_; }
  int placeCount() const {
    int n = 0;
    for (const Place& p : places_) n += p.used;
    return n;
  }
  int deviceCount() const {
    int n = 0;
    for (const Device& d : devices_) n += d.used;
    return n;
  }

 private:
  struct Landmark {
    uint64_t key;
    uint32_t first;
    uint32_t last;
    uint32_t places;
    int8_t rssi;
    bool used;
    bool confirmed;
  };

  struct Place {
    uint64_t landmarks[kPlaceLandmarks];
    uint32_t arrived;
    uint32_t last;
    uint8_t count;
    bool used;
    bool fresh;  // Still collecting its landmarks.
  };

  static int bits(uint32_t v) { return __builtin_popcount(v); }
  static const Rule& rule(const Device& d) { return kRules[static_cast<int>(d.kind)]; }

  // Devices

  Device* findDevice(uint64_t key) {
    for (Device& d : devices_) {
      if (d.used && d.key == key) return &d;
    }
    return nullptr;
  }

  // Eviction order: seen only briefly, then one place, then stale suspects.
  // A flood of made-up addresses only ever replaces itself or one-place entries.
  Device* claimDevice(uint32_t now) {
    Device* victim = nullptr;
    int victimRank = 0;
    for (Device& d : devices_) {
      if (!d.used) return &d;
      const int seen = bits(d.places);
      if (seen >= 2 && (d.level != Level::None || now - d.last < 30 * kMinute)) continue;
      const int rank = seen >= 2 ? seen : (d.last - d.first >= kBriefSighting ? 1 : 0);
      if (victim == nullptr || rank < victimRank ||
          (rank == victimRank && now - d.last > now - victim->last)) {
        victim = &d;
        victimRank = rank;
      }
    }
    return victim;
  }

  void noteSender(Device& d, uint32_t sender, uint32_t now) {
    if (d.senderCount == 0 || now - d.windowStart > kCrowdWindow) {
      d.windowStart = now;
      d.senders[0] = sender;
      d.senderCount = 1;
      return;
    }
    for (int i = 0; i < d.senderCount && i < kCrowdSenders - 1; i++) {
      if (d.senders[i] == sender) return;
    }
    if (d.senderCount < kCrowdSenders - 1) {
      d.senders[d.senderCount++] = sender;
    } else if (current_ >= 0) {
      d.crowded |= 1u << current_;
    }
  }

  void credit(Device& d, uint32_t now) {
    // Around a move it is unclear which place a sighting belongs to.
    const bool settled = current_ >= 0 && differentChecks_ == 0 &&
                         now - places_[current_].arrived >= kPlaceSettle;
    if (settled) d.places |= 1u << current_;
    if (bits(d.places) <= 1) d.leftFirst = now;
  }

  Level judge(const Device& d, uint32_t now) const {
    const Rule& r = rule(d);
    int seen = bits(d.places);
    if (d.kind == Kind::Fingerprint) {
      seen = bits(d.places & ~d.crowded);
      int visited = 0;
      for (int i = 0; i < kMaxPlaces; i++) {
        const Place& p = places_[i];
        const bool crowded = d.crowded & (1u << i);
        if (p.used && !crowded && now - p.last <= now - d.first) visited++;
      }
      if (seen * 100 < visited * kFingerprintPresencePercent) return Level::None;
    }
    const uint32_t together = d.last - d.leftFirst;
    if (seen >= r.followingPlaces && together >= r.followingMinutes * kMinute) return Level::Following;
    if (seen >= r.possiblePlaces && together >= r.possibleMinutes * kMinute) return Level::Possible;
    return Level::None;
  }

  static bool alarming(const Device& d, uint32_t now) {
    return d.used && d.level != Level::None && now - d.last < kAlarmLinger;
  }

  void trust(Device& d) {
    if (!isTrusted(d.key)) {
      // When full, the oldest entry makes room.
      trusted_[trustedNext_] = d.key;
      trustedNext_ = (trustedNext_ + 1) % kMaxTrusted;
      if (trustedCount_ < kMaxTrusted) trustedCount_++;
      trustChanged_ = true;
    }
    d.used = false;
  }

  void expire(uint32_t now) {
    for (Device& d : devices_) {
      if (d.used && now - d.last > kDeviceForget) d.used = false;
      if (d.used && d.muted && now - d.mutedAt >= kMuteTime) d.muted = false;
    }
    for (Landmark& l : landmarks_) {
      if (l.used && now - l.last > kLandmarkForget) l.used = false;
    }
    for (int i = 0; i < kMaxPlaces; i++) {
      if (places_[i].used && i != current_ && now - places_[i].last > kPlaceForget) dropPlace(i);
    }
  }

  // Places

  void hearLandmark(const Sighting& s, uint32_t now) {
    if (s.rssi < kLandmarkMinRssi) return;
    Landmark* l = findLandmark(s.key);
    if (l == nullptr) {
      l = claimLandmark(now);
      if (l == nullptr) return;
      *l = Landmark{s.key, now, now, 0, s.rssi, true, false};
      return;
    }
    if (now - l->first >= kLandmarkConfirm) l->confirmed = true;
    // Coming back after a gap starts a new stay.
    if (now - l->last > kLandmarkPresent) l->first = now;
    l->last = now;
    l->rssi = static_cast<int8_t>((l->rssi * 3 + s.rssi) / 4);
  }

  Landmark* findLandmark(uint64_t key) {
    for (Landmark& l : landmarks_) {
      if (l.used && l.key == key) return &l;
    }
    return nullptr;
  }

  Landmark* claimLandmark(uint32_t now) {
    Landmark* victim = nullptr;
    for (Landmark& l : landmarks_) {
      if (!l.used) return &l;
      if (l.confirmed && now - l.last <= kLandmarkPresent) continue;
      if (victim == nullptr || (victim->confirmed && !l.confirmed) ||
          (victim->confirmed == l.confirmed && now - l.last > now - victim->last)) {
        victim = &l;
      }
    }
    return victim;
  }

  static bool present(const Landmark& l, uint32_t now) {
    return l.used && l.confirmed && now - l.last <= kLandmarkPresent &&
           bits(l.places) < kTravellingPlaces;
  }

  // Measured against the smaller set, so a burst of fake networks cannot make
  // familiar surroundings look new.
  bool matches(const Place& p, int presentCount, uint32_t now) {
    int shared = 0;
    int usable = 0;
    for (int i = 0; i < p.count; i++) {
      const Landmark* l = findLandmark(p.landmarks[i]);
      if (l != nullptr && bits(l->places) >= kTravellingPlaces) continue;
      usable++;
      if (l != nullptr && present(*l, now)) shared++;
    }
    const int smaller = usable < presentCount ? usable : presentCount;
    return shared * 3 > smaller;
  }

  void checkPlace(uint32_t now) {
    int count = 0;
    for (const Landmark& l : landmarks_) count += present(l, now);
    if (count < kMinLandmarks) {
      differentChecks_ = 0;
      return;  // Too few networks to tell; assume nothing changed.
    }
    if (current_ >= 0 && matches(places_[current_], count, now)) {
      differentChecks_ = 0;
      stay(now);
      return;
    }
    if (current_ >= 0 && ++differentChecks_ < kPlaceChangeChecks) return;
    differentChecks_ = 0;

    int next = -1;
    for (int i = 0; i < kMaxPlaces && next < 0; i++) {
      if (places_[i].used && i != current_ && matches(places_[i], count, now)) next = i;
    }
    if (next < 0) next = createPlace(now);
    current_ = next;
    places_[next].arrived = now;
    stay(now);
  }

  int createPlace(uint32_t now) {
    int slot = -1;
    for (int i = 0; i < kMaxPlaces; i++) {
      if (!places_[i].used) {
        slot = i;
        break;
      }
      if (i == current_) continue;
      if (slot < 0 || now - places_[i].last > now - places_[slot].last) slot = i;
    }
    dropPlace(slot);
    places_[slot].used = true;
    places_[slot].fresh = true;
    return slot;
  }

  void dropPlace(int i) {
    const uint32_t keep = ~(1u << i);
    for (Device& d : devices_) {
      d.places &= keep;
      d.crowded &= keep;
    }
    for (Landmark& l : landmarks_) l.places &= keep;
    memset(&places_[i], 0, sizeof(places_[i]));
  }

  void stay(uint32_t now) {
    Place& p = places_[current_];
    p.last = now;
    if (p.fresh && now - p.arrived >= kPlaceLearn) p.fresh = false;

    // Strongest first, so a crowded street keeps its best landmarks.
    while (true) {
      Landmark* best = nullptr;
      for (Landmark& l : landmarks_) {
        if (!present(l, now) || contains(p, l.key)) continue;
        // After the first moments only lasting networks join; otherwise a slow
        // walk would drag the place along with it.
        if (!p.fresh && l.last - l.first < kLandmarkAdopt) continue;
        if (best == nullptr || l.rssi > best->rssi) best = &l;
      }
      if (best == nullptr) break;
      if (!addLandmark(p, best->key)) break;
    }
    for (Landmark& l : landmarks_) {
      if (l.used && l.confirmed && now - l.last <= kPlaceCheckEvery) l.places |= 1u << current_;
    }
  }

  static bool contains(const Place& p, uint64_t key) {
    for (int i = 0; i < p.count; i++) {
      if (p.landmarks[i] == key) return true;
    }
    return false;
  }

  bool addLandmark(Place& p, uint64_t key) {
    if (p.count < kPlaceLandmarks) {
      p.landmarks[p.count++] = key;
      return true;
    }
    if (p.fresh) return false;
    for (uint64_t& old : p.landmarks) {
      if (findLandmark(old) == nullptr) {  // Unheard for kLandmarkForget.
        old = key;
        return true;
      }
    }
    return false;
  }

  Device devices_[kMaxDevices];
  Landmark landmarks_[kMaxLandmarks];
  Place places_[kMaxPlaces];
  uint64_t trusted_[kMaxTrusted] = {};
  int trustedCount_ = 0;
  int trustedNext_ = 0;
  int current_ = -1;
  int differentChecks_ = 0;
  uint32_t lastCheck_ = 0;
  uint32_t learnStart_ = 0;
  bool checkedOnce_ = false;
  bool learning_ = false;
  bool trustChanged_ = false;
};

}  // namespace backsight
