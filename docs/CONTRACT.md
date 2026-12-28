# Backsight build contract

Backsight tells a person when the same phone, tracker or hotspot keeps turning up as they move.
Two products: `firmware/` (ESP32, LED and beeper) and `app/` (Flutter, Android and iOS).

## Honest limits (never claim otherwise, anywhere)
- Phones rotate their radio addresses. A follower with radios off, or whose address changed, can be missed.
- Someone on the same bus or train looks the same as a follower. A match is a reason to look, not proof.
- An app cannot see other phones' probe requests, and cannot cut off another person's phone. "Block" means: sound the alarm at once whenever that device is near.
- IP addresses are visible only for devices on the same Wi-Fi network as the user.
- iOS does not let apps scan Wi-Fi networks, and hides Find My tags from apps. iOS already warns about those itself.
- No jamming, no deauth, no connecting to or probing strangers' devices.

## Facts for legal text
- No account, no server, no ads, no analytics, no crash reporting, no third-party SDK. Nothing leaves the phone unless the user shares a report, sends a text or makes a call.
- Data kept on the phone only: radio identifiers (Bluetooth address or iOS identifier, Wi-Fi BSSID/SSID), advertised names, signal strength, times, the user's GPS positions, emergency contacts the user types, labels, settings.
- Stored encrypted (AES-256-GCM, key in Android Keystore / iOS Keychain). Excluded from cloud backup. Kept 7 days by default (1, 7 or 30), trusted and blocked devices until removed. User can export and erase all.
- Optional app lock with fingerprint, face or screen lock. Optional hiding from screenshots and recents.
- The local network scan is started only by the user, contacts only private addresses on the user's own Wi-Fi subnet, and must be used only on networks they own or may scan.
- Emergency text opens the phone's own messages app already filled in; the user presses send. Emergency call opens the dialer.
- Publisher legal name, contact email and address are NOT known: write them as `[PUBLISHER NAME]`, `[CONTACT EMAIL]`, `[POSTAL ADDRESS]`, `[GOVERNING LAW]`.
- Application ID / bundle ID: `app.backsight.mobile`. Version 1.0.0 (1). Min Android 8.0 (API 26), target 36; iOS 15.

## Native bridge
MethodChannel `backsight/native`, EventChannel `backsight/events`. All times are epoch ms ints.

Methods:
- `info` -> {platform:"android"|"ios", sdk:int, version:String, country:String (ISO alpha-2 upper from network then SIM then locale, or ""), wifiScan:bool}
- `permissions`, `requestPermissions` -> {location, nearby, notifications: "granted"|"denied"|"blocked"}; ("blocked" = must go to system settings; on API<31 nearby follows location)
- `radios` -> {bluetooth:bool, wifi:bool, location:bool}
- `openSettings` {page:"app"|"bluetooth"|"location"|"wifi"|"battery"|"security"}
- `start` -> {ok:bool, error:String?}; `stop`; `isRunning` -> bool
- `setStatus` {title, body}  text of the ongoing notification
- `alert` {id, title, body}  high-priority notification with vibration; tapping emits event open
- `cancelAlert` {id}
- `siren` {on:bool}  loud looping siren on the alarm stream at full volume; restores volume on stop
- `dial` {number}, `sms` {numbers:[String], body}, `share` {subject, text}
- `locate` -> {t, lat, lon, acc} or null  one position taken now, within about 6 s; also works with scanning off
- `exportFile` {name, bytes} -> bool  the user picks where to save; false if they back out
- `wifiInfo` -> {connected:bool, ssid, bssid, ip, gateway, prefix:int, dns:[String], rssi:int, linkMbps:int, freq:int, vpn:bool} (missing values null)
- `loadVault` -> Uint8List? ; `saveVault` {bytes} (atomic, encrypted) ; `wipeVault` (deletes file and key). Throw PlatformException code "vault" on failure; never silently return null for a corrupt vault.
- `authenticate` {reason} -> bool ; `canAuthenticate` -> bool
- `secureScreen` {on}  Android FLAG_SECURE; iOS privacy cover when inactive
- `takeOpened` -> String?  alert id that launched the app, once

Events (maps):
- {type:"ble", t, items:[{id, name:String?, rssi:int, company:int?, mfr:String? (hex, without company id), services:[String] (lowercase; 4 hex digits for 16-bit, else full), serviceData:{uuid:hex}, addrType:"public"|"static"|"resolvable"|"nonresolvable"|"unknown", connectable:bool, tx:int?}]}  batched every 2 s, one entry per id with the strongest rssi
- {type:"wifi", t, items:[{bssid, ssid, rssi, freq, security:String}]}  only fresh scan results
- {type:"fix", t, lat, lon, acc, speed}
- {type:"state", running, bluetooth, wifi, location}  on change
- {type:"open", id}
- {type:"stopped"}  user pressed Stop on the notification
Events are queued (bounded) while Dart is not listening.
