# Apple privacy and permissions

Pages checked on 27 December 2026:

- App Review Guidelines: https://developer.apple.com/app-store/review/guidelines/
- App privacy details: https://developer.apple.com/app-store/app-privacy-details/

## Nutrition label

Choose "Data Not Collected".

Apple defines "collect" as sending data off the device so that the developer or its partners can access it for longer than needed to serve the request. Backsight processes location and identifiers on the phone and has no server. Reports, texts and calls are sent by the user to people the user picks.

Tracking: No. Do not show the App Tracking Transparency prompt.

Change the label before release if any SDK, server call or crash reporter is added. The app also needs a privacy manifest that says the same and lists any required-reason APIs used by the app or by Flutter.

## Background location

Background modes: `location`, `bluetooth-central` and `audio`. Audio is only for the siren, so that it keeps sounding if the screen locks. If App Review objects to it, remove `audio` from `Info.plist`; the siren then stops when the phone is locked.

Ask for "While Using the App" only. Scanning starts with the app on screen, and Core Location can then continue in the background with the system indicator showing. "Always" is not needed for this.

Justification for App Review:

"The user starts scanning to learn whether the same device keeps turning up as they move. Each sighting is saved with the user's position. Comparing positions is how the app separates a device that travels with the user from one that stays in one place, so scanning is of little use without it. Location runs only while the user has scanning on, and the system indicator is visible. The user can stop at any time. Positions are encrypted on the phone and are not sent to us."

Relevant rules:

- 2.5.4: background modes only for their intended purpose. Location must do real work and must not be there just to keep Bluetooth running.
- 5.1.1: clear purpose strings, consent, minimum data and a privacy policy inside the app.
- 5.1.5: location only where it is directly relevant. Location APIs should not be used to provide emergency services, so do not present Backsight as one.
- 1.1.6: no false features, including fake trackers.
- 1.7: apps for reporting crime must involve local police. Backsight does not submit reports to anyone. Do not call the export a police report.

## Limit to disclose

Apple says background Bluetooth scans must name the services they look for. A general scan for every nearby device works only while the app is on screen.
Source: https://developer.apple.com/documentation/corebluetooth/cbcentralmanager/scanforperipherals(withservices:options:)

The App Store description and terms say this. The app should say it too, where the user starts a scan on iPhone. Leaving it out risks a 2.3.1 rejection for misleading marketing.

## Purpose strings

They are in `app/ios/Runner/Info.plist`: Bluetooth, location in use, precise location, local network and Face ID.

## Entitlement request

Access Wi-Fi Information, `com.apple.developer.networking.wifi-info`. The app uses it to show the name and details of the network the phone is joined to. Turn it on for the App ID `app.backsight.mobile` and in Xcode. An Apple engineer has said on the developer forums that reading the current network does not need Apple's approval. The user must also allow precise location.
Source: https://developer.apple.com/documentation/networkextension/nehotspotnetwork/fetchcurrent(completionhandler:)

If App Review asks: "The app shows the user the name of the Wi-Fi network they are on before they scan it, so they can confirm it is their own. The name is not sent to us."

Not requested:

- Multicast networking. The scan contacts single addresses and does not need it.
- Critical Alerts. Apple approves this case by case. Without it, notifications follow the user's silent and Focus settings. Do not promise alerts that break through them.

## Encryption

The app encrypts its own records with AES-256-GCM. App Store Connect asks about this. The publisher must confirm which export exemption applies before setting `ITSAppUsesNonExemptEncryption`.
