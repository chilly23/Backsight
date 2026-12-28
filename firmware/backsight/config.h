// Board and wiring settings. Any of these can also be set with -D build flags.
#pragma once

#include "sdkconfig.h"

#if CONFIG_IDF_TARGET_ESP32
#ifndef PIN_LED
#define PIN_LED 25
#endif
#ifndef PIN_BUZZER
#define PIN_BUZZER 26
#endif
#ifndef PIN_BUTTON
#define PIN_BUTTON 0
#endif
#elif CONFIG_IDF_TARGET_ESP32S3
#ifndef PIN_LED
#define PIN_LED 4
#endif
#ifndef PIN_BUZZER
#define PIN_BUZZER 5
#endif
#ifndef PIN_BUTTON
#define PIN_BUTTON 0
#endif
#elif CONFIG_IDF_TARGET_ESP32C3
#ifndef PIN_LED
#define PIN_LED 4
#endif
#ifndef PIN_BUZZER
#define PIN_BUZZER 5
#endif
#ifndef PIN_BUTTON
#define PIN_BUTTON 9  // The BOOT button is GPIO9 on the C3.
#endif
#else
#error "Backsight supports the ESP32, ESP32-S3 and ESP32-C3."
#endif

// 0: passive buzzer, driven with a tone. 1: active buzzer, switched on and off.
#ifndef BUZZER_ACTIVE
#define BUZZER_ACTIVE 0
#endif
#ifndef BUZZER_TONE_HZ
#define BUZZER_TONE_HZ 2700
#endif
// Set to 1 for buzzer modules that sound when the pin is low.
#ifndef BUZZER_ACTIVE_LOW
#define BUZZER_ACTIVE_LOW 0
#endif
// Set to 1 if the LED is wired from 3V3 to the pin.
#ifndef LED_ACTIVE_LOW
#define LED_ACTIVE_LOW 0
#endif

// The radio only listens, so channels 12 and 13 are fine to visit everywhere.
#ifndef WIFI_FIRST_CHANNEL
#define WIFI_FIRST_CHANNEL 1
#endif
#ifndef WIFI_LAST_CHANNEL
#define WIFI_LAST_CHANNEL 13
#endif
#ifndef WIFI_DWELL_MS
#define WIFI_DWELL_MS 230
#endif

#ifndef USE_BLE
#define USE_BLE 1
#endif

// Prints hashed identifiers to Serial at 115200. Leave off for normal wear.
#ifndef BACKSIGHT_DEBUG
#define BACKSIGHT_DEBUG 0
#endif

static_assert(WIFI_FIRST_CHANNEL >= 1 && WIFI_LAST_CHANNEL <= 13 &&
                  WIFI_FIRST_CHANNEL <= WIFI_LAST_CHANNEL,
              "Wi-Fi channels must be within 1 to 13");
