# Google Play declarations

Policies checked on 27 December 2026. The Developer Program Policy page then showed an effective date of 9 December 2026. Compare every answer with the final merged manifest before submitting.

## Data safety

Policy: https://support.google.com/googleplay/android-developer/answer/10787469

Google defines "collect" as sending data off the device. Data processed only on the device is not declared.

| Question | Answer | Why |
| --- | --- | --- |
| Does the app collect or share any of the required user data types? | No | Nothing is sent to the publisher or a third party by the app. Reports and texts are sent by the user, through an app the user picks. |
| Account creation | None | There is no account. |
| Independent security review | No | None has been done. Do not claim one. |

Change these answers if any SDK, crash reporter, map, update check or server call is added. Location, device identifiers and contact details would then need declaring.

A "no data collected" answer does not remove the need for a privacy policy or for in-app disclosure.

## Location

Policy: https://support.google.com/googleplay/android-developer/answer/9799150

- Request precise location while the app is in use. Do not declare `ACCESS_BACKGROUND_LOCATION`.
- The user starts scanning on screen. A foreground service of type `location` continues it. It ends when the user presses Stop.
- Google allows this only when the service continues something the user started and ends when that purpose is complete. If the reviewer treats it as background access, the background location form, approval and a video of 30 seconds or less are required.
- Do not start scanning by itself after a restart. That would not be a user action.

### Disclosure shown before the location prompt

Policy: https://support.google.com/googleplay/android-developer/answer/10144311

It must appear in the app, on its own, before the system prompt, with a clear button to agree. Back or Home must not count as consent.

> Backsight collects location data to enable repeat-device alerts and sighting records, even when the app is closed or not in use, while scanning is on. It also records Bluetooth and Wi-Fi signals from devices around you. This stays on your phone. Press Stop to end it.

Buttons: "Agree" and "Not now".

"Collects" is Google's required wording for this notice. It does not change the Data safety answer.

## Foreground services

Policy: https://support.google.com/googleplay/android-developer/answer/9888379
Declaration guide: https://support.google.com/googleplay/android-developer/answer/13392821
Service types: https://developer.android.com/develop/background-work/services/fgs/service-types

Each declared type needs a description, the effect of interruption, a use case and a video link.

### FOREGROUND_SERVICE_LOCATION

- Use case: choose Other. The presets cover location sharing, navigation and geofencing, and Backsight does none of these. Geofencing stops being an approved use on 27 January 2027.
- Description: "The user presses Start to scan for devices that keep turning up as they move. Each sighting is saved on the phone with the user's position, so the app can tell a device that moves with the user from one that stays in one place. A notification is shown the whole time and has a Stop button. No location leaves the phone unless the user shares it."
- If deferred or interrupted: "Sightings made while the user walks or travels would be lost or have no position. The app could not compare places, and the alert would come late or not at all. The user expects scanning to continue with the phone in a pocket."

Video:

1. Open the app. Show the disclosure, the tap to agree and the system location prompt.
2. Press Start. Show the notification.
3. Go to the Home screen and lock the phone. Show that scanning continues.
4. Show a device with sightings at more than one place.
5. Press Stop on the notification. Show that the service has ended.

### FOREGROUND_SERVICE_CONNECTED_DEVICE

- Use case: choose Other. The preset is continuous data transfer to an external device.
- Description: "While the user has scanning on, the app receives Bluetooth advertisements from nearby devices to check whether the same one keeps turning up. This needs the phone's Bluetooth radio for as long as the user is moving. The app does not pair with or connect to those devices. The user starts it, sees a notification throughout and can stop it there."
- If deferred or interrupted: "Bluetooth broadcasts last a moment. A device missed while scanning is paused cannot be recovered later, so repeat sightings and the blocked-device alarm would fail."

Video:

1. Press Start in the app with a Bluetooth accessory nearby.
2. Show the accessory appearing in the list.
3. Block it, leave the app and show the alarm when it is detected.
4. Press Stop on the notification. Show that detection ends.

Record the app itself, not system Bluetooth settings.

Risk: Google's guide expects this video to show pairing and interaction with an external device, and Android's documentation points apps that only scan towards the Bluetooth scan API. A reviewer may reject the type. Fallback: remove `connectedDevice` and its permission, run the service as `location` only, and test Bluetooth scanning with the screen off before resubmitting. Do not claim that the app pairs with devices.

## Permissions

This is the expected list. Remove any the build does not use, and explain any that are not listed here.

| Permission | Reason |
| --- | --- |
| `ACCESS_FINE_LOCATION`, `ACCESS_COARSE_LOCATION` | Position of each sighting, and one position when the user taps Text my position with the app open. Needed for Wi-Fi scan results and for Bluetooth scanning on Android 11 and lower. |
| `BLUETOOTH_SCAN` | Receive Bluetooth advertisements. Do not set `neverForLocation`, because sightings are combined with location. |
| `BLUETOOTH`, `BLUETOOTH_ADMIN`, up to API 30 | The same on older Android versions. |
| `ACCESS_WIFI_STATE`, `CHANGE_WIFI_STATE` | Read nearby networks and request a scan. |
| `INTERNET`, `ACCESS_NETWORK_STATE` | Scan of the user's own Wi-Fi network. No server is contacted. |
| `NEARBY_WIFI_DEVICES` | Wi-Fi scanning on Android 13 and later. |
| `RECEIVE_BOOT_COMPLETED` | After a restart, a notification says that scanning is off. Scanning does not start by itself. |
| `WAKE_LOCK` | Keeps the check running with the screen off while the user has scanning on. |
| `POST_NOTIFICATIONS` | Alerts and the scanning notification. |
| `FOREGROUND_SERVICE` and the types above | Continue a scan the user started. |
| `USE_BIOMETRIC` | Optional app lock. |

The app should not request SMS, call, contacts, background location or all-packages permissions. The emergency buttons open the phone's own messages app and dialer.

## Stalkerware position

Policy: https://support.google.com/googleplay/android-developer/answer/9888380
Monitoring flag: https://support.google.com/googleplay/android-developer/answer/12955211

Google bans apps that take personal data from a device and send it to someone else for monitoring. It allows monitoring apps only for parents and children or for employers and staff, with the `isMonitoringTool` flag. Tracking another adult, such as a partner, is banned even with their permission.

Backsight is not a monitoring app, and the flag should not be set. Use this if a reviewer asks:

"Backsight runs on the user's own phone, for that user. It sends no data to another person or to the publisher. It cannot show another person's location remotely, read their phone or identify who owns a device. A notification is always visible while it scans, and the app icon is not hidden. The terms ban using it to follow, monitor or locate anyone."

Keep it that way:

- Never market it for checking on a partner, child or employee.
- Never use the words "spy", "secret" or "track someone".
- Keep the notification visible whenever scanning is on.
- Describe the screenshot and recents setting as privacy for the user's own records. Do not call it a hidden or stealth mode.
- Do not add remote access, live sharing or automatic sending.

Remaining risk: a user could watch for a known device to see when its owner is near. The range is short and the terms forbid it, but the app cannot prevent it.

## Misleading claims

Policy: https://support.google.com/googleplay/android-developer/answer/9888077

The listing must describe what the app does and must not claim what a phone cannot do. Keep the "What it can't do" section. Do not say that the app detects stalkers, finds every tracker, blocks phones or keeps anyone safe.

## Device and network abuse

Policy: https://support.google.com/googleplay/android-developer/answer/9888379

The app does not jam, disconnect or connect to the devices it notices. The network scan is started by the user, stays on private addresses in the user's own subnet and tries a few common ports. It does not try passwords or read content.

## Content rating

Answer the questionnaire from the final build. Expected answers:

- Violence, sexual content, language, drugs, gambling: No
- Users can interact or exchange content with each other in the app: No
- Digital purchases: No, unless the publisher adds a price inside the app
- Shares the user's current location with others: Yes. The emergency text can include it. The user sends it, but Yes is the cautious answer.

## Target audience

Choose 18 and over. The terms say the same, and the store listing should not appeal to children.

## Other forms

- Ads: No
- App access: All functions are available without a login
- Government app, financial features, health features: No
