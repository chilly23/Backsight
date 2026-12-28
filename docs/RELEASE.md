# Release checklist

Only the publisher can do these. They are in the order they block launch.

## Blocks everything

- [ ] Decide who the publisher is, and the contact email, postal address and governing law.
- [ ] Check the name "Backsight" against trademark registers and both stores in every launch country. A quick web search found no app with this name. That is not a clearance.
- [ ] Have a lawyer review the privacy policy, terms and safety text for each launch country. Ask about:
  - who is responsible under GDPR and the DPDP Act for data held only on the user's phone
  - recording bystanders' radio identifiers
  - governing law, liability limits and the 18+ rule
  - Apple's standard licence or a custom one
- [ ] Replace every bracketed placeholder in `docs/legal` and `docs/store`. In the in-app copies, check that the publisher and governing law wording matches.
- [ ] Host `privacy-policy.html` and `terms.html` at public addresses that need no login. Add a support page.

## Blocks the Android release

- [ ] Open a Google Play developer account and finish identity checks.
- [ ] New personal account? Run a closed test with at least 12 testers for 14 days in a row.
- [ ] Back up the signing key and its passwords in two places, one offline. Never put them in the project folder or in source control.
- [ ] Test the signed release build on real phones: Android 8, 11, 12 and 16, from at least three makers. Cover scanning with the screen off, battery saver, denied permissions, alarm volume, emergency text and call, erase, and restart.
- [ ] Walk, drive and take a train with it. Record what it misses and what it flags by mistake.
- [ ] Compare the final manifest with `store/play-declarations.md`. Record the videos and submit the forms.

## Later: iPhone (not part of the first release)

- [ ] Join the Apple Developer Program.
- [ ] Build, sign and archive on a Mac with Xcode. The iPhone version cannot be built on Windows.
- [ ] Turn on Access Wi-Fi Information for `app.backsight.mobile`.
- [ ] Test on real iPhones, including iOS 15. Check exactly what is detected with the screen locked, and correct the listing if it differs.
- [ ] Answer the export compliance question.
- [ ] Record the review video and complete `store/apple-privacy.md`.

## Before pressing publish

- [ ] Take screenshots from the release builds, with no real addresses or device names.
- [ ] Give trader details to both stores if you sell or distribute in the EU as a business.
- [ ] Check emergency numbers and the UK helpline number again.
- [ ] Read the store policies again. They change.
- [ ] Start with one country or a staged rollout, and answer the contact address.

## If you sell the ESP32 device

- [ ] Get advice on radio, electrical and product safety rules first, such as CE, UKCA, FCC and WPC. The firmware has no approvals.
