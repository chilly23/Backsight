// Detection thresholds. Raise places or minutes for fewer false alarms,
// lower them for earlier warnings.
#pragma once

#include <stdint.h>

namespace backsight {

constexpr uint32_t kSecond = 1000;
constexpr uint32_t kMinute = 60 * kSecond;
constexpr uint32_t kHour = 60 * kMinute;

struct Rule {
  int8_t minRssi;  // Weaker sightings do not count towards a place.
  uint8_t possiblePlaces;
  uint8_t possibleMinutes;
  uint8_t followingPlaces;
  uint8_t followingMinutes;
};

// Indexed by Kind. Minutes run from leaving the first shared place.
constexpr Rule kRules[] = {
    {-82, 3, 10, 4, 20},  // Address
    {-82, 3, 20, 4, 30},  // BleRandom: ordinary phones rotate within about 17 minutes.
    {-78, 4, 15, 6, 30},  // NamedProbe
    {-72, 6, 30, 9, 60},  // Fingerprint
    {-65, 3, 12, 4, 25},  // AccessPoint: must be close, or a tall mast would qualify.
};

// A fingerprint must also turn up in this share of the places visited.
constexpr int kFingerprintPresencePercent = 70;
// This many addresses sharing one fingerprint within the window means several
// phones of that model are here, so the place proves nothing.
constexpr int kCrowdSenders = 3;
constexpr uint32_t kCrowdWindow = 10 * kSecond;

// Place detection.
constexpr int8_t kLandmarkMinRssi = -86;
constexpr int kMinLandmarks = 3;                          // Fewer networks: cannot judge movement.
constexpr uint32_t kLandmarkConfirm = 5 * kSecond;        // Heard again after this long to count.
constexpr uint32_t kLandmarkPresent = 45 * kSecond;       // Still here if heard this recently.
constexpr uint32_t kLandmarkForget = 10 * kMinute;
constexpr uint32_t kPlaceCheckEvery = 10 * kSecond;
constexpr int kPlaceChangeChecks = 3;                     // Checks in a row that must agree.
constexpr uint32_t kPlaceSettle = 30 * kSecond;           // No credit right after arriving.
constexpr uint32_t kPlaceLearn = 90 * kSecond;            // New landmarks accepted this long.
constexpr uint32_t kLandmarkAdopt = 10 * kMinute;         // Later ones must stay this long.
constexpr int kTravellingPlaces = 3;                      // Networks that move with the wearer.
constexpr uint32_t kPlaceForget = 24 * kHour;

// Memory and alarms.
constexpr uint32_t kDeviceForget = 4 * kHour;
constexpr uint32_t kBriefSighting = 30 * kSecond;
constexpr uint32_t kAlarmLinger = 5 * kMinute;            // Alarm ends this long after the last sighting.
constexpr uint32_t kMuteTime = 10 * kMinute;

// Learning the wearer's own devices.
constexpr int8_t kLearnMinRssi = -58;
constexpr uint32_t kLearnBefore = 60 * kSecond;
constexpr uint32_t kLearnAfter = 30 * kSecond;

// Table sizes.
constexpr int kMaxDevices = 320;
constexpr int kMaxLandmarks = 160;
constexpr int kMaxPlaces = 32;  // One bit each in a uint32_t.
constexpr int kPlaceLandmarks = 24;
constexpr int kMaxTrusted = 64;

}  // namespace backsight
