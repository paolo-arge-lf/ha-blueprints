[![Open your Home Assistant instance and show the blueprint import dialog with a specific blueprint pre-filled.](https://my.home-assistant.io/badges/blueprint_import.svg)](https://my.home-assistant.io/redirect/blueprint_import/?blueprint_url=https%3A%2F%2Fgithub.com%2Fpaolo-arge-lf%2Fha-blueprints%2Fblob%2Fmain%2Febike-charger%2Febike-charger.yaml)

Charge an e-bike through a smart plug with power monitoring. The blueprint runs each charging session from start to a confirmed shutoff.

**At a glance**

- **Off-peak charging.** Press Start during peak and the session waits for off-peak pricing. A full charge stops when peak begins; an 80% session pauses and resumes afterwards.
- **80% or full.** An 80% session stops on a battery sensor or a calibrated wattage rule. A full charge ends when the charger finishes.
- **Confirmed shutoff.** The plug is retried until it reports off, you get an alert if it doesn't, and new starts wait until it does.

![The companion dashboard on a phone: charging, scheduled for off-peak, and the Settings page](https://raw.githubusercontent.com/paolo-arge-lf/ha-blueprints/main/ebike-charger/images/overview.png)

> **Safety.** This is for convenience, not fire or battery protection. Use the bike maker's charger, charge only while someone is home and awake, and check that the plug actually switches off. Home Assistant cannot switch off a plug that is offline.

The full guide, with the helper table, dashboard setup, tuning, and troubleshooting, is the [README on GitHub](https://github.com/paolo-arge-lf/ha-blueprints/tree/main/ebike-charger).

## Features

- **Fail-safe stops** at the session deadline, on stale power readings, when no charging is detected, on a manual plug shutoff, and after a Home Assistant restart.
- **The plug's own button** works as Start and Stop, on plugs that report a local press as a switch change.
- **Start needs a person**: the dashboard, the Companion app, a voice assistant, or the plug's button. Stop works from anywhere, so a bedtime or leaving-home automation can end charging.
- **Notifications** when charging finishes or stops unexpectedly (with the reason), when a scheduled start begins, when shutoff is unconfirmed, and when off-peak pricing starts. Optional actions send them to your phone.
- **Logbook entries** for each stop, with the reason and the last power reading.
- **Companion dashboard** on one phone screen: status and live power, one Start/Stop button, the two charge toggles, today's tariff as a colored 24-hour bar, the last session, and 6 hours of power.

## Tested hardware

Any switch with a power sensor in watts should work. Developed and tested with:

| | Charger | Smart plug |
| --- | --- | --- |
| Product | Lectric Battery Charger, 1 Pin (54.6 V DC, 2 A) | IKEA GRILLPLATS plug, smart (E2491-NA), Matter over Thread |
| In Home Assistant | Not connected; the plug measures it | `switch`, power `sensor` in W, energy `sensor` in kWh |
| Power | About 107–117 W while charging, under 1 W when finished | Rated 1800 W / 15 A at 120 V |

What this pair taught the blueprint:

- **Select the energy sensor** if your plug has one. The GRILLPLATS stops sending power reports while the wattage holds steady, and its energy counter shows the charge is still going.
- **Raise the stale reading cutoff to 300 s** for a plug that drops off its network for a few minutes. The default 120 s would have ended one full charge 17 minutes early.
- **Calibrate the 80% wattage rule** against the bike's battery display before relying on it. A cutoff below the charger's starting draw stops a session within minutes; 0 W turns the rule off.
- **Set the plug's Power-on behavior to Off**, so the charger stays off when power returns after an outage.

## Requirements

- Home Assistant 2024.10 or later, with the Logbook integration (part of the default configuration).
- A smart plug with a switch and a power sensor in W. An energy sensor in kWh is optional, but needed for plugs that go quiet at a steady wattage.
- 12 helpers, which hold the session state and the settings. Create them in the UI from the helper table in the README, or all at once by saving [helpers.yaml](https://github.com/paolo-arge-lf/ha-blueprints/blob/main/ebike-charger/helpers.yaml) as a package.

## Install

1. Create the helpers.
2. Select the **Import blueprint** button at the top. To import by hand, go to **Settings → Automations & scenes → Blueprints → Import blueprint** and paste the GitHub URL: `https://github.com/paolo-arge-lf/ha-blueprints/blob/main/ebike-charger/ebike-charger.yaml`
3. Create an automation from **Supervised off-peak e-bike charger**. Pick the plug's switch and sensors, and set **Peak days** for your tariff. The collapsed **Helpers** section is already filled in with the helper table's entity IDs.
4. Optionally, add phone notifications (below) and the [dashboard](https://github.com/paolo-arge-lf/ha-blueprints/blob/main/ebike-charger/dashboard.yaml).
5. Run a supervised test: turn **Stop at 80%** and **Off-peak only** off, press **Start charging**, watch the power, and check that the plug switches off when the charge ends. Set the 80% cutoff from what you measured.

![The automation editor: the plug, peak days, and phone notifications up front, with Helpers, timing, and the battery sensor collapsed](https://raw.githubusercontent.com/paolo-arge-lf/ha-blueprints/main/ebike-charger/images/blueprint-inputs.png)

## Using it

| Toggles | What Start does |
| --- | --- |
| Both off | Charges now, to full, even during peak. |
| **Stop at 80%** on | Charges now and stops at the 80% estimate. |
| **Off-peak only** on | Charges to full off-peak. During peak, Start schedules the session for peak end. Peak start ends it. |
| Both on | Charges to 80% off-peak. Peak pauses the session, which resumes after peak within its original deadline. |

## Phone notifications

Add an action under **Phone notifications → Notification actions**, and pick the alerts under **Run them for**. Keep the actions quick, without waits or delays.

```yaml
- action: notify.mobile_app_your_phone
  data:
    title: "{{ notification_title }}"
    message: "{{ notification_message }}"
```

## YAML

The blueprint is about 51 KB, over the forum's 32,000-character post limit, so it can't go in this post, even folded. Import it with the button at the top, or read it on GitHub: [ebike-charger.yaml](https://github.com/paolo-arge-lf/ha-blueprints/blob/main/ebike-charger/ebike-charger.yaml).

Current version: 1.2.1. Questions and issues are welcome in this topic or on [GitHub](https://github.com/paolo-arge-lf/ha-blueprints/issues).
