**Supervised off-peak e-bike charger · Version 1.2.2**

Use a power-monitoring smart plug to charge your e-bike during off-peak hours. Choose a full charge or stop at about 80%. The bike doesn’t need to connect to Home Assistant. The blueprint checks that the plug switched off and alerts you if it can’t confirm shutoff.

[![Import blueprint](https://my.home-assistant.io/badges/blueprint_import.svg)](https://my.home-assistant.io/redirect/blueprint_import/?blueprint_url=https%3A%2F%2Fgithub.com%2Fpaolo-arge-lf%2Fha-blueprints%2Fblob%2Fmain%2Febike-charger%2Febike-charger.yaml)

[Setup guide and troubleshooting](https://github.com/paolo-arge-lf/ha-blueprints/tree/main/ebike-charger) · [Blueprint YAML](https://github.com/paolo-arge-lf/ha-blueprints/blob/main/ebike-charger/ebike-charger.yaml) · [Dashboard YAML](https://github.com/paolo-arge-lf/ha-blueprints/blob/main/ebike-charger/dashboard.yaml)

> **Supervise every charge.** Use the charger supplied with your bike or a replacement approved for it. Stay home, awake and present while charging. A scheduled or paused session can start automatically, so cancel it before you leave or go to sleep. Check that the plug actually switches off. Home Assistant can’t turn off an offline plug or provide fire or battery protection.

## How it works

Say your peak rate runs from 4 to 9 pm. At 8:15 pm, turn on **Off-peak only** and press **Start**. The plug stays off, the dashboard shows the scheduled start, and Home Assistant notifies you when charging starts at 9 pm. You can cancel with **Stop** any time before then.

![Phone dashboard showing an active charge, a scheduled start and the settings screen](https://raw.githubusercontent.com/paolo-arge-lf/ha-blueprints/main/ebike-charger/images/overview.png)

Two toggles control what happens when you press **Start**.

| Stop at 80% | Off-peak only | What happens |
| --- | --- | --- |
| Off | Off | Charge now to full, even during peak hours. |
| On | Off | Charge now to the 80% target, even during peak hours. |
| Off | On | Wait for off-peak hours if necessary. Charge to full or stop when the next peak period begins. |
| On | On | Wait for off-peak hours if necessary. Charge to the 80% target, pausing during peak hours and resuming afterwards if time remains. |

**A pause keeps the original deadline.** Suppose you start an 80% session at 3 pm with both toggles on and a four-hour limit. Charging pauses at 4 pm when peak pricing begins. At 7 pm the session expires, and **Charging stopped** reports one hour of charging. The plug stays off at 9 pm.

A person starts each session. You can also use the plug’s physical button if its integration reports a local press as a switch change. Other automations can press **Stop**, so a bedtime routine can cancel a scheduled start or end a charge.

## What you need

- Home Assistant 2024.10 or later with the Logbook integration.
- A smart plug rated for your charger, with a switch and a power sensor in watts. Select the cumulative energy sensor in kWh too if the plug stops reporting power at steady loads.
- Helpers for the controls, settings and session history. The supplied package creates all 12, including two optional cutoff controls.

For **full charging**, the blueprint looks for sustained power draw followed by a drop to standby. For **80% charging**, use a battery percentage sensor or a binary sensor that switches on at 80% if your bike provides one. Otherwise, you can estimate 80% with a wattage threshold and a minimum time above or below it. The right threshold depends on your charger and battery.

## What I measured

I tested a Lectric 1-pin charger (54.6 V DC, 2 A) with an IKEA GRILLPLATS E2491-NA smart plug using Matter over Thread. The charger drew about 107–110 W at startup, climbed to 112–114 W, then tapered to around 30 W before dropping below 1 W when full.

Two details made a difference on this setup.

- **The power reading can stay flat.** During one charge the meter sat at 108.1 W for 40 minutes. The energy counter kept advancing, so the blueprint could tell the charger was still drawing power.
- **A wattage cutoff needs calibration.** With **At or above** selected, a cutoff close to the starting draw can stop charging within minutes. Compare the readings with the bike’s battery display over several charges before relying on the estimate. Leave the cutoff at 0 W to disable the wattage rule.

## Setup and first test

1. Create the helpers using the [helper table](https://github.com/paolo-arge-lf/ha-blueprints/tree/main/ebike-charger#helpers) or save [helpers.yaml](https://github.com/paolo-arge-lf/ha-blueprints/blob/main/ebike-charger/helpers.yaml) as `/config/packages/ebike_charger.yaml` with packages enabled and restart Home Assistant. Use one method only.
2. Click **Import blueprint** above. For manual import, open **Settings → Automations & scenes → Blueprints → Import blueprint** and paste `https://github.com/paolo-arge-lf/ha-blueprints/blob/main/ebike-charger/ebike-charger.yaml`.
3. Create an automation from **Supervised off-peak e-bike charger**. Select the switch and sensors, set **Peak days** for your tariff, and save. The **Helpers** section uses the entity IDs from the table by default.
4. Set the peak start and end times and a session time limit appropriate for your charger and battery. If the plug has a **Power-on behavior** setting, select **Off** so it stays off after a power outage.
5. Optionally, [set up the dashboard](https://github.com/paolo-arge-lf/ha-blueprints/tree/main/ebike-charger#dashboard). It shows live watts, the tariff schedule, the last plug-on interval and six hours of power history. Replace the example plug and sensor IDs with yours.
6. For the first supervised test, turn both toggles off. Press **Start charging**, then **Stop charging** and verify that the plug switches off. For a full test, start a fresh session, watch the power readings through completion and verify shutoff again.

![Automation editor showing the plug, peak days and optional phone notifications](https://raw.githubusercontent.com/paolo-arge-lf/ha-blueprints/main/ebike-charger/images/blueprint-inputs.png)

## Stops and notifications

The blueprint requests shutoff if it detects no charging at startup, loses fresh power readings, reaches the session deadline or finds an interrupted session after a Home Assistant restart. The Logbook records the stop reason and the last power reading when available.

- **Charging finished** and **Charging stopped** give the reason and total charging time. Pressing **Stop** yourself skips this alert.
- **Scheduled charging started** tells you when a scheduled session begins. If the charger is idle when off-peak pricing starts, you receive no alert.
- **Shutoff unconfirmed** means the plug hasn’t reported `off` in time. Check it in person. The automation retries shutoff and blocks new starts until the plug confirms `off`.

Charging time adds up the time the plug was on, excluding scheduled waits and pauses. If you charge for 30 minutes before a peak pause and 15 minutes after it, the notification reports **45 minutes**. The dashboard’s **Last session** shows the final **15 minutes**.

To receive alerts on your phone, add the following under **Phone notifications → Notification actions**. Replace `notify.mobile_app_your_phone` with your phone’s action and choose the events under **Run them for**. Keep the actions short and avoid waits or delays.

```yaml
- action: notify.mobile_app_your_phone
  data:
    title: "{{ notification_title }}"
    message: "{{ notification_message }}"
```

If you try this with a different charger, I’d be interested in the power readings you see at startup, around 80% and when full. You can reply here or [open a GitHub issue](https://github.com/paolo-arge-lf/ha-blueprints/issues).
