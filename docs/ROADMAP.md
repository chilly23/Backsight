# Backsight roadmap

Ideas for later versions, best first. None of this is in 1.0.

Rating of the concept on 27 December 2026: 7/10 as an idea, 5/10 as a business as it stands. Item 1 is what would raise both.

## What is weak today

- Phones change their radio address about every 15 minutes. The app joins old and new addresses when the match is clean, and loses some. A follower with radios off is invisible.
- People on the same bus or train look like a tail.
- iPhone and Android already warn about unknown trackers for free.
- iPhone apps cannot scan Wi-Fi, cannot see AirTags, and are restricted in the background.
- The thresholds (20 minutes, 3 places, 800 m) are reasoned guesses. They have been run on simulated journeys only.

## 1. Pair the gadget with the app

The ESP32 can receive Wi-Fi frames that no app is allowed to see. Send its findings to the phone over Bluetooth and the app gets a sense it cannot have alone, on iPhone too.

- Needs: an authenticated, encrypted Bluetooth link with pairing by button press; a small message format; a battery and case.
- Send fingerprints only, never raw addresses.
- Done when: a phone that the app alone misses is reported by the pair on a real walk.

## 2. Measure it

- 20 real trips: 10 with a friend following, 10 without. Walk, car, bus, train, crowded market.
- Write down for each: caught or missed, minutes until the alarm, false alarms.
- Set the thresholds from the results and publish the numbers.
- Do this before any marketing. Until then, make no claim about how often it works.

## 3. Learn regular routes

- Recognise a trip made at the same time on several days and demand more evidence on it.
- Suggest "someone on your commute" for devices that only ever appear there.
- Risk: a stalker who learns the commute. Never silence a device fully, only raise the bar, and show it in the list.

## 4. Pick who it is for

Journalists, people leaving abusive partners and security staff have a specific risk. "Everyone" does not.

- Talk to a stalking or domestic abuse service before designing for survivors. Their phone may already be watched by the person they fear.
- Consider a disguised icon and name only after that advice. App stores have rules on hidden apps.

## 5. Smaller improvements

- Languages: Hindi, Tamil, Kannada and others. The text is short enough to do well.
- A check-in timer: if you don't confirm by a set time, the app prompts you to text your position.
- Home screen widget and Quick Settings tile to start and stop.
- A lock screen shortcut to SOS.
- Phone vibration patterns that differ for "tail" and "blocked", so you don't need to look.
- Wear OS and Apple Watch alerts.
- Signed evidence export, so a report can be shown to be unaltered.
- A street map under the trail. It would need map downloads, which breaks the promise that nothing leaves the phone. Use offline map packs or leave it out.

## Not worth doing

- Jamming, or knocking a phone off its network. Illegal in most countries.
- Naming the owner of a device. It cannot be done honestly.
- Accounts and cloud sync. The records are sensitive, and not holding them is the main selling point.

## Next: battery while standing still

From the review on 28 December 2026. The app scans at full rate even at home. Measure first (check 23 in `release/START-HERE.txt`), then add a slow mode in `ProtectionService`, `LocationFeed` and `WifiScanner`:

- Enter after 10 minutes of good fixes (50 m or better) within 80 m of one point. Position every 60 s, Wi-Fi every 90 to 120 s, Bluetooth unchanged.
- Leave at once when a fix is outside that circle, or when no good fix came for 2.5 minutes.
- Keep `GPS_HOLD_MS` above 2.5 times the interval, or rough network fixes will look like movement.
- Cost: a blocked Wi-Fi hotspot can be noticed up to two minutes late.
