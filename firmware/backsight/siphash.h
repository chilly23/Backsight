// SipHash-2-4. Every identifier goes through this with a per-device random key
// before it is kept, so no raw address stays in memory or flash.
#pragma once

#include <stddef.h>
#include <stdint.h>

namespace backsight {

struct Salt {
  uint8_t bytes[16];
};

class SipHash {
 public:
  explicit SipHash(const Salt& salt) {
    const uint64_t k0 = load(salt.bytes);
    const uint64_t k1 = load(salt.bytes + 8);
    v0_ = k0 ^ 0x736f6d6570736575ULL;
    v1_ = k1 ^ 0x646f72616e646f6dULL;
    v2_ = k0 ^ 0x6c7967656e657261ULL;
    v3_ = k1 ^ 0x7465646279746573ULL;
  }

  void add(uint8_t byte) {
    block_ |= static_cast<uint64_t>(byte) << (8 * (length_ & 7));
    if ((++length_ & 7) == 0) flush();
  }

  void add(const uint8_t* data, size_t len) {
    for (size_t i = 0; i < len; i++) add(data[i]);
  }

  uint64_t finish() {
    block_ |= static_cast<uint64_t>(length_ & 0xff) << 56;
    flush();
    v2_ ^= 0xff;
    for (int i = 0; i < 4; i++) round();
    return v0_ ^ v1_ ^ v2_ ^ v3_;
  }

 private:
  static uint64_t load(const uint8_t* p) {
    uint64_t v = 0;
    for (int i = 7; i >= 0; i--) v = (v << 8) | p[i];
    return v;
  }
  static uint64_t rotl(uint64_t x, int b) { return (x << b) | (x >> (64 - b)); }

  void round() {
    v0_ += v1_; v1_ = rotl(v1_, 13); v1_ ^= v0_; v0_ = rotl(v0_, 32);
    v2_ += v3_; v3_ = rotl(v3_, 16); v3_ ^= v2_;
    v0_ += v3_; v3_ = rotl(v3_, 21); v3_ ^= v0_;
    v2_ += v1_; v1_ = rotl(v1_, 17); v1_ ^= v2_; v2_ = rotl(v2_, 32);
  }

  void flush() {
    v3_ ^= block_;
    round();
    round();
    v0_ ^= block_;
    block_ = 0;
  }

  uint64_t v0_, v1_, v2_, v3_;
  uint64_t block_ = 0;
  uint32_t length_ = 0;
};

}  // namespace backsight
