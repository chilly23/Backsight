# Backsight for ESP32

A small receiver with one LED and one beeper. It listens for phones, trackers and hotspots, and tells you when the same one keeps turning up as you move from place to place. It has no screen and no phone link, and it never transmits.

Works on the ESP32, ESP32-S3 and ESP32-C3. The code compiles for all three and its logic is tested on a computer. It has not yet been tried on real hardware, so test it with a friend's phone before you rely on it.

## Wiring

| Board | LED | Buzzer | Button |
|---|---|---|---|
| ESP32 | GPIO25 | GPIO26 | BOOT (GPIO0) |
| ESP32-S3 | GPIO4 | GPIO5 | BOOT (GPIO0) |
| ESP32-C3 | GPIO4 | GPIO5 | BOOT (GPIO9) |

- LED: pin, 330 ohm resistor, LED long leg. Short leg to GND.
- Passive buzzer (needs a tone, the default): pin to one leg, 100 ohm resistor in series, other leg to GND.
- Active buzzer (beeps on plain DC): set `BUZZER_ACTIVE` to 1 in `config.h`. If it draws more than about 20 mA, switch it with an NPN transistor: pin, 1 k resistor, base; emitter to GND; buzzer between the collector and the supply.
- Buzzer modules that sound when the pin is low: set `BUZZER_ACTIVE_LOW` to 1.

Pins and options are in `backsight/config.h`.

## Flashing

**Arduino IDE.** Install "esp32 by Espressif Systems" 3.3.12 in the Boards Manager, open `backsight/backsight.ino`, pick your board and port, and press Upload.

**arduino-cli.** Use `esp32`, `esp32s3` or `esp32c3`:

    arduino-cli compile --fqbn esp32:esp32:esp32 backsight
    arduino-cli upload --fqbn esp32:esp32:esp32 -p COM5 backsight

**Ready-made files.** `release/` has one file per board and buzzer type. Write it at address 0:

    esptool --chip esp32 --port COM5 write-flash 0x0 release/backsight-1.0.0-esp32-passive.bin

This also clears learned devices. `SHA256SUMS` lets you check the files.

## Lights and beeps

| Meaning | LED | Beeper |
|---|---|---|
| Starting: not enough Wi-Fi networks heard yet to judge movement | Even slow blink | One chirp |
| Watching | Short faint blink every 10 seconds | Silent |
| Possible follower | Two flashes every 3 seconds | Two beeps, again every 5 minutes |
| Following | Fast flashing | Three beeps, again every minute |
| Learning | Bright and dim, twice a second | Silent |
| Learned | One long flash | One long beep |
| Error | Two quick flashes and a long one | One long beep every minute |

An alarm ends 5 minutes after the device was last heard. It returns at once if the device comes back within 4 hours. A radio error restarts the board after a minute. If the error pattern plays only once, flash storage failed: detection still works, but learned devices may not be saved.

## Button

Use it only after the board has started. Holding BOOT while powering on enters flashing mode.

- **Short press:** mutes the current alarm for 10 minutes. The LED keeps showing it, and a new follower still beeps.
- **Hold 3 seconds** until the LED stays on, then release: trusts everything within a few metres, now and for the next 30 seconds. Do this at home, with your own phone, watch and earbuds beside the board and the phone's Wi-Fi settings open so that it sends signals. No long beep means nothing new was close enough.
- **Hold 10 seconds:** forgets all learned devices.

Do not learn in a crowd: you could end up trusting the person you are worried about. Up to 64 entries are kept, then the oldest is replaced.

## How it decides

When most Wi-Fi networks around you have been replaced by others, you are in a new place. Places you return to are recognised. A device must be heard clearly in several places over enough minutes:

| What was recognised | Possible | Following |
|---|---|---|
| Fixed address | 3 places, 10 min | 4 places, 20 min |
| Random Bluetooth address | 3 places, 20 min | 4 places, 30 min |
| Phone signature and a network name it asks for | 4 places, 15 min | 6 places, 30 min |
| Phone signature alone | 6 places, 30 min | 9 places, 60 min |
| Hotspot, close by | 3 places, 12 min | 4 places, 25 min |

A signature is shared by every phone of the same model. It counts only if heard in at least 70% of the places visited, and not in places where several such phones were present.

These numbers are in `backsight/tuning.h`. Higher places or minutes mean fewer false alarms and later warnings. `minRssi` closer to zero means the device must be nearer.

## Limits

- An alarm is a reason to look around, not proof. Someone on the same bus or train looks the same as a follower.
- Silence is not proof of safety. Phones change their addresses, and a phone with its radios off, or one that stays quiet, is missed.
- It needs at least three Wi-Fi networks in range to notice movement. In open country, or at speed between stops, it cannot judge.
- It hears only 2.4 GHz Wi-Fi and Bluetooth Low Energy.
- Your own phone can cause alarms until it is learned, and again after its address changes.
- Learning a phone by its signature also hides other phones of that model.
- Someone with the right equipment could hide from it or trigger it on purpose.
- What it has heard is lost when power is removed. Learned devices are kept.

If you feel in danger, go somewhere with people and call your local emergency number.

## Privacy and law

Addresses and network names are turned into salted hashes as they are read, and only those hashes are remembered. Only learned devices are written to flash. The salt is on the same chip, so someone who has the board and the skill could test whether a known address was learned. Nothing is sent anywhere. Serial output is off unless you set `BACKSIGHT_DEBUG` to 1, and then shows hashes only.

It receives only, and does not jam, connect to or probe anything. Rules on receiving radio signals and handling device identifiers differ between countries. Check yours, and use it only for your own safety, never to track other people. It is supplied as is, without warranty, and is not a certified safety device.

## Tests

Any C++17 compiler will do:

    g++ -std=c++17 -Wall -Wextra -o test_backsight test/test_backsight.cpp
    ./test_backsight
