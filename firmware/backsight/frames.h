// Parsers for 802.11 frames and Bluetooth advertising reports.
// Everything here reads hostile radio input: each access is length-checked and
// anything malformed is dropped. No Arduino dependency.
#pragma once

#include <string.h>

#include "siphash.h"

namespace backsight {

enum class Kind : uint8_t {
  Address,      // Address that stays the same: strong evidence.
  BleRandom,    // Random Bluetooth address: strong, but only once it outlives normal rotation.
  NamedProbe,   // Probe fingerprint plus the network name it asked for: medium.
  Fingerprint,  // Probe fingerprint alone, shared by every phone of that model: weak.
  AccessPoint,  // Network or hotspot.
};
constexpr int kKindCount = 5;

struct Sighting {
  uint64_t key;
  uint32_t sender;  // Hash of the transmitting address, to notice a shared fingerprint.
  Kind kind;
  int8_t rssi;
};

constexpr size_t kMacHeader = 24;
constexpr int kMaxSightingsPerFrame = 8;

struct SightingList {
  Sighting items[kMaxSightingsPerFrame];
  int count = 0;
  void add(const Sighting& s) {
    if (count < kMaxSightingsPerFrame) items[count++] = s;
  }
};

inline bool isProbeRequest(uint8_t fc0) { return fc0 == 0x40; }
inline bool isBeacon(uint8_t fc0) { return fc0 == 0x80; }
// Data frame going from a client to its access point.
inline bool isClientData(uint8_t fc0, uint8_t fc1) {
  return (fc0 & 0x0f) == 0x08 && (fc1 & 0x03) == 0x01;
}

inline bool usableAddress(const uint8_t* mac) {
  if (mac[0] & 0x01) return false;  // Group address, never a real sender.
  uint8_t any = 0;
  for (int i = 0; i < 6; i++) any |= mac[i];
  return any != 0;
}

inline bool locallyAdministered(const uint8_t* mac) { return mac[0] & 0x02; }

class FrameParser {
 public:
  explicit FrameParser(const Salt& salt) : salt_(salt) {}
  void setSalt(const Salt& salt) { salt_ = salt; }

  // `truncated` means the capture kept only the first `len` bytes of a longer frame.
  void wifi(const uint8_t* f, size_t len, bool truncated, int8_t rssi, SightingList& out) const {
    if (f == nullptr || len < kMacHeader) return;
    const uint8_t* sender = f + 10;
    if (!usableAddress(sender)) return;

    if (isBeacon(f[0])) {
      out.add({accessPointKey(f + 16), 0, Kind::AccessPoint, rssi});
    } else if (isClientData(f[0], f[1])) {
      // A randomised address stays fixed while joined to a network, so it still counts.
      out.add({hash('W', sender, 6), 0, Kind::Address, rssi});
    } else if (isProbeRequest(f[0])) {
      probe(f, len, truncated, rssi, out);
    }
  }

  // One HCI packet from the Bluetooth controller.
  void hci(const uint8_t* p, size_t len, SightingList& out) const {
    if (p == nullptr || len < 5) return;
    if (p[0] != 0x04 || p[1] != 0x3e || p[3] != 0x02) return;
    if (static_cast<size_t>(p[2]) + 3 != len) return;
    size_t at = 5;
    for (uint8_t left = p[4]; left > 0; left--) {
      // Event type, address type, address, data length.
      if (len - at < 9) return;
      const uint8_t addressType = p[at + 1];
      uint8_t mac[6];
      for (int i = 0; i < 6; i++) mac[i] = p[at + 7 - i];
      const uint8_t dataLen = p[at + 8];
      at += 9;
      if (dataLen > 31 || len - at < static_cast<size_t>(dataLen) + 1) return;
      at += dataLen;
      const int8_t rssi = static_cast<int8_t>(p[at++]);
      if (addressType > 1 || rssi > 20) continue;  // 127 means no reading.
      const bool isPublic = addressType == 0;
      out.add({hash(isPublic ? 'P' : 'R', mac, 6), 0,
               isPublic ? Kind::Address : Kind::BleRandom, rssi});
    }
  }

  // One router often announces several networks whose addresses differ only in the
  // first byte or the last digit. They count as one landmark.
  uint64_t accessPointKey(const uint8_t* bssid) const {
    uint8_t body[5];
    memcpy(body, bssid + 1, 5);
    body[4] &= 0xf0;
    return hash('A', body, sizeof(body));
  }

 private:
  uint64_t hash(uint8_t domain, const uint8_t* data, size_t len) const {
    SipHash h(salt_);
    h.add(domain);
    h.add(data, len);
    return h.finish();
  }

  void probe(const uint8_t* f, size_t len, bool truncated, int8_t rssi, SightingList& out) const {
    const uint8_t* sender = f + 10;
    // The +HTC bit adds a four-byte field after the header.
    size_t at = kMacHeader + ((f[1] & 0x80) ? 4 : 0);

    SipHash print(salt_);
    print.add('F');
    int described = 0;
    const uint8_t* name = nullptr;
    uint8_t nameLen = 0;

    while (at < len) {
      const bool whole = len - at >= 2 && len - at - 2 >= f[at + 1];
      if (!whole) {
        if (!truncated) return;
        break;
      }
      const uint8_t id = f[at];
      const uint8_t size = f[at + 1];
      const uint8_t* body = f + at + 2;
      at += 2 + static_cast<size_t>(size);

      if (id == 0) {
        if (size > 32) return;
        if (size > 0 && name == nullptr) {
          name = body;
          nameLen = size;
        }
        continue;
      }
      if (id == 3) continue;  // Channel number changes with every hop.
      print.add(id);
      described++;
      if (id == 221) {
        // Only the vendor and type: the rest can hold counters or serial numbers.
        addField(print, body, size < 4 ? size : 4);
      } else if (id == 1 || id == 50 || id == 45 || id == 191 || id == 127) {
        addField(print, body, size);
      } else if (id == 255 && size > 0) {
        addField(print, body, body[0] == 35 ? size : 1);  // 35 is HE capabilities.
      }
    }

    if (!locallyAdministered(sender)) {
      out.add({hash('W', sender, 6), 0, Kind::Address, rssi});
      return;
    }
    // Too little detail would lump unrelated devices together.
    if (described < 3) return;

    const uint32_t senderHash = static_cast<uint32_t>(hash('S', sender, 6));
    const uint64_t fingerprint = print.finish();
    out.add({fingerprint, senderHash, Kind::Fingerprint, rssi});
    if (name != nullptr) {
      SipHash named(salt_);
      named.add('N');
      for (int i = 0; i < 8; i++) named.add(static_cast<uint8_t>(fingerprint >> (8 * i)));
      named.add(name, nameLen);
      out.add({named.finish(), senderHash, Kind::NamedProbe, rssi});
    }
  }

  static void addField(SipHash& h, const uint8_t* data, uint8_t len) {
    h.add(len);
    h.add(data, len);
  }

  Salt salt_;
};

}  // namespace backsight
