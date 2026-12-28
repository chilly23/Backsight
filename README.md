# Backsight

Tells you when the same phone, tracker or hotspot keeps turning up as you move.

| Part | What it is |
| --- | --- |
| `app/` | Phone app (Flutter). Android ships first; the iPhone code is there but has never been compiled |
| `app_egui/` | The same Android app in Rust with egui, to compare. Its own app ID, the same rules and record format |
| `firmware/` | ESP32 with one LED and one beeper |
| `release/` | Local signed outputs; excluded from this source repository |
| `docs/RELEASE.md` | What is left to do before a store launch |
| `docs/ROADMAP.md` | Ideas for later versions |
| `docs/CONTRACT.md` | How the Dart and native parts talk, and what the app must never claim |
| `docs/legal`, `docs/store` | Policies to host, store texts, declarations, artwork |

## How it decides

A device is a tail when it has stayed with you for 20 minutes, through at least 3 places, the furthest two at least 800 metres apart. Sensitivity changes those numbers. A tag that has left its owner needs less. Devices at safe places and devices you trust do not count. A blocked device sets off the alarm on sight.

A place is about 250 metres across. Without a position, the app treats a different set of Wi-Fi networks as a new place. The ESP32 always works that way.

## Build

Needs Flutter 3.47.7, JDK 17 and the Android SDK.

```
cd app
flutter test
flutter build apk --release --target-platform android-arm64
flutter build appbundle --release
```

A release build needs `app/android/key.properties` and the keystore it points to. Neither is in version control. Back both up: without them you cannot update a published app.

The Rust version, which is signed with the same key:

```
cd app_egui/rust && cargo test
sh app_egui/tool/build.sh
```

`SHOTS=folder cargo test --test screens` also saves a picture of every screen. After changing a dependency, run `node app_egui/tool/licences.mjs`.

Store artwork and the iPhone icon: `flutter test tool/render_art.dart`.

## Project status and license

Prototype detection rules identify recurring radio observations; they do not prove a person is following you. Device identifiers, permissions and platform restrictions affect results. Review the contract and release notes before use.

Original code is MIT licensed; bundled fonts and dependencies keep their own notices. Signing keys and generated release files are excluded.
