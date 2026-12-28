// Receive-only Wi-Fi and Bluetooth capture.
//
// Wi-Fi runs in promiscuous mode with no station and no access point, so nothing
// is ever sent. Bluetooth talks to the controller directly over HCI and asks for a
// passive scan: no host stack is started, so there is nothing that could
// advertise, connect or send scan requests. Leaving the host stack out also saves
// enough flash and RAM for both radios to run on the classic ESP32. They share one
// antenna; the Bluetooth window below takes about a fifth of the time.
#pragma once

#include <Arduino.h>
#include <esp_event.h>
#include <esp_netif.h>
#include <esp_wifi.h>

#include "config.h"
#include "frames.h"

#if USE_BLE
#include <esp32-hal-alloc-ble-mem.h>  // Keeps the core from freeing Bluetooth memory at boot.
#include <esp32-hal-bt.h>
#include <esp_bt.h>
#endif

namespace backsight {

enum class Source : uint8_t { Wifi, Bluetooth };

// Beacons, data headers and advertising reports.
struct ShortFrame {
  Source source;
  int8_t rssi;
  uint8_t len;
  uint8_t data[48];
};

struct ProbeFrame {
  int8_t rssi;
  bool truncated;
  uint16_t len;
  uint8_t data[320];
};

class Radio {
 public:
  bool begin() {
    shortQueue_ = xQueueCreateStatic(kShortSlots, sizeof(ShortFrame), shortStore_, &shortControl_);
    probeQueue_ = xQueueCreateStatic(kProbeSlots, sizeof(ProbeFrame), probeStore_, &probeControl_);
    if (!shortQueue_ || !probeQueue_ || !beginWifi()) return false;
#if USE_BLE
    return beginBluetooth();
#else
    return true;
#endif
  }

  void hop(uint32_t now) {
    if (now - lastHop_ < WIFI_DWELL_MS) return;
    lastHop_ = now;
    channel_ = channel_ >= WIFI_LAST_CHANNEL ? WIFI_FIRST_CHANNEL : channel_ + 1;
    failedHops_ = esp_wifi_set_channel(channel_, WIFI_SECOND_CHAN_NONE) == ESP_OK ? 0 : failedHops_ + 1;
  }

  bool healthy() const { return failedHops_ < 20; }

  bool next(ShortFrame& out) { return xQueueReceive(shortQueue_, &out, 0) == pdTRUE; }
  bool next(ProbeFrame& out) { return xQueueReceive(probeQueue_, &out, 0) == pdTRUE; }

 private:
  static constexpr int kShortSlots = 96;
  static constexpr int kProbeSlots = 20;

  bool beginWifi() {
    if (esp_netif_init() != ESP_OK) return false;
    const esp_err_t loop = esp_event_loop_create_default();
    if (loop != ESP_OK && loop != ESP_ERR_INVALID_STATE) return false;

    wifi_init_config_t init = WIFI_INIT_CONFIG_DEFAULT();
    init.nvs_enable = 0;
    if (esp_wifi_init(&init) != ESP_OK) return false;
    if (esp_wifi_set_storage(WIFI_STORAGE_RAM) != ESP_OK) return false;
    if (esp_wifi_set_mode(WIFI_MODE_NULL) != ESP_OK) return false;

    // "01" is the worldwide setting. It only widens what may be listened to.
    wifi_country_t country = {};
    country.cc[0] = '0';
    country.cc[1] = '1';
    country.schan = 1;
    country.nchan = 13;
    country.policy = WIFI_COUNTRY_POLICY_MANUAL;
    if (esp_wifi_set_country(&country) != ESP_OK) return false;
    if (esp_wifi_start() != ESP_OK) return false;

    wifi_promiscuous_filter_t filter = {};
    filter.filter_mask = WIFI_PROMIS_FILTER_MASK_MGMT | WIFI_PROMIS_FILTER_MASK_DATA;
    if (esp_wifi_set_promiscuous_filter(&filter) != ESP_OK) return false;
    if (esp_wifi_set_promiscuous_rx_cb(onWifi) != ESP_OK) return false;
    if (esp_wifi_set_promiscuous(true) != ESP_OK) return false;
    channel_ = WIFI_FIRST_CHANNEL;
    return esp_wifi_set_channel(channel_, WIFI_SECOND_CHAN_NONE) == ESP_OK;
  }

  // Runs in the Wi-Fi task: check, copy, return.
  static void onWifi(void* buffer, wifi_promiscuous_pkt_type_t type) {
    if (buffer == nullptr || (type != WIFI_PKT_MGMT && type != WIFI_PKT_DATA)) return;
    const auto* packet = static_cast<const wifi_promiscuous_pkt_t*>(buffer);
    if (packet->rx_ctrl.rx_state != 0) return;
    size_t len = packet->rx_ctrl.sig_len;
    if (len < kMacHeader + 4) return;
    len -= 4;  // Checksum.
    const uint8_t* frame = packet->payload;

    if (type == WIFI_PKT_MGMT && isProbeRequest(frame[0])) {
      static ProbeFrame probe;  // Only this task uses it; too big for its stack.
      probe.rssi = packet->rx_ctrl.rssi;
      probe.truncated = len > sizeof(probe.data);
      probe.len = probe.truncated ? sizeof(probe.data) : len;
      memcpy(probe.data, frame, probe.len);
      xQueueSend(probeQueue_, &probe, 0);
      return;
    }

    if (type == WIFI_PKT_DATA) {
      if (!isClientData(frame[0], frame[1])) return;
      // One busy client can send thousands of frames a second.
      static uint8_t lastSender[6];
      static uint32_t lastTime;
      const uint32_t now = millis();
      if (now - lastTime < 1000 && memcmp(lastSender, frame + 10, 6) == 0) return;
      memcpy(lastSender, frame + 10, 6);
      lastTime = now;
    } else if (!isBeacon(frame[0])) {
      return;
    }
    ShortFrame item;
    item.source = Source::Wifi;
    item.rssi = packet->rx_ctrl.rssi;
    item.len = kMacHeader;
    memcpy(item.data, frame, kMacHeader);
    xQueueSend(shortQueue_, &item, 0);
  }

#if USE_BLE
  bool beginBluetooth() {
    if (!btStartMode(BT_MODE_BLE)) return false;
    static const esp_vhci_host_callback_t callbacks = {onHciReady, onHci};
    if (esp_vhci_host_register_callback(&callbacks) != ESP_OK) return false;

    static const uint8_t reset[] = {0x01, 0x03, 0x0c, 0};
    // Default events plus LE events (bit 61).
    static const uint8_t eventMask[] = {0x01, 0x01, 0x0c, 8, 0xff, 0xff, 0xff, 0xff, 0xff, 0x1f, 0x00, 0x20};
    // Passive scan, 160 ms interval, 32 ms window (units of 0.625 ms).
    static const uint8_t scanParams[] = {0x01, 0x0b, 0x20, 7, 0x00, 0x00, 0x01, 0x33, 0x00, 0x00, 0x00};
    // Scan on, repeats reported.
    static const uint8_t scanOn[] = {0x01, 0x0c, 0x20, 2, 0x01, 0x00};
    return command(reset, sizeof(reset)) && command(eventMask, sizeof(eventMask)) &&
           command(scanParams, sizeof(scanParams)) && command(scanOn, sizeof(scanOn));
  }

  static bool command(const uint8_t* packet, size_t len) {
    uint8_t copy[16];
    if (len > sizeof(copy)) return false;
    memcpy(copy, packet, len);
    const uint16_t opcode = packet[1] | (packet[2] << 8);
    const uint32_t start = millis();
    while (!esp_vhci_host_check_send_available()) {
      if (millis() - start > 1000) return false;
      delay(1);
    }
    commandResult_ = 0;
    esp_vhci_host_send_packet(copy, len);
    while (millis() - start < 2000) {
      const uint32_t result = commandResult_;
      if (result >> 16 == opcode) return (result & 0xff) == 0;
      delay(1);
    }
    return false;
  }

  static void onHciReady() {}

  // Runs in the Bluetooth controller task.
  static int onHci(uint8_t* data, uint16_t len) {
    if (data == nullptr || len < 4 || data[0] != 0x04) return 0;
    if (data[1] == 0x0e && len >= 7) {  // Command complete: opcode, then status.
      commandResult_ = (static_cast<uint32_t>(data[5]) << 24) | (static_cast<uint32_t>(data[4]) << 16) | data[6];
    } else if (data[1] == 0x3e && len <= sizeof(ShortFrame::data)) {
      ShortFrame item;
      item.source = Source::Bluetooth;
      item.rssi = 0;
      item.len = len;
      memcpy(item.data, data, len);
      xQueueSend(shortQueue_, &item, 0);
    }
    return 0;
  }

  static inline volatile uint32_t commandResult_ = 0;
#endif

  static inline QueueHandle_t shortQueue_ = nullptr;
  static inline QueueHandle_t probeQueue_ = nullptr;
  static inline StaticQueue_t shortControl_;
  static inline StaticQueue_t probeControl_;
  static inline uint8_t shortStore_[kShortSlots * sizeof(ShortFrame)];
  static inline uint8_t probeStore_[kProbeSlots * sizeof(ProbeFrame)];

  uint32_t lastHop_ = 0;
  int channel_ = WIFI_FIRST_CHANNEL;
  int failedHops_ = 0;
};

}  // namespace backsight
