// Keeps the salt and the trusted devices in flash. Only salted hashes are stored.
#pragma once

#include <Preferences.h>
#include <esp_random.h>

#include "tracker.h"

namespace backsight {

class TrustStore {
 public:
  // Call with the radio running, which gives esp_random() real entropy.
  bool load(Salt& salt, Tracker& tracker) {
    esp_fill_random(salt.bytes, sizeof(salt.bytes));  // Used if flash fails.
    if (!prefs_.begin("backsight", false)) return false;
    if (prefs_.getBytesLength("salt") != sizeof(salt.bytes) ||
        prefs_.getBytes("salt", salt.bytes, sizeof(salt.bytes)) != sizeof(salt.bytes)) {
      return renew(salt);
    }
    uint64_t keys[kMaxTrusted];
    const size_t size = prefs_.getBytesLength("trusted");
    if (size == 0) return true;
    if (size > sizeof(keys) || size % sizeof(uint64_t) != 0 ||
        prefs_.getBytes("trusted", keys, size) != size) {
      prefs_.remove("trusted");
      return false;
    }
    tracker.setTrusted(keys, size / sizeof(uint64_t));
    return true;
  }

  bool save(const Tracker& tracker) {
    const size_t size = tracker.trustedCount() * sizeof(uint64_t);
    if (size == 0) return true;
    return prefs_.putBytes("trusted", tracker.trusted(), size) == size;
  }

  // Erases the trusted list and makes a new salt, so old hashes mean nothing.
  bool renew(Salt& salt) {
    esp_fill_random(salt.bytes, sizeof(salt.bytes));
    if (!prefs_.clear()) return false;
    return prefs_.putBytes("salt", salt.bytes, sizeof(salt.bytes)) == sizeof(salt.bytes);
  }

 private:
  Preferences prefs_;
};

}  // namespace backsight
