# Supervised off-peak e-bike charger

**Version 1.2.2** · [Changelog](#changelog)

<!--
Blueprints Exchange post checklist:
1. Published at https://github.com/paolo-arge-lf/ha-blueprints/tree/main/ebike-charger.
   The blueprint's source_url and the badge below point to its ebike-charger.yaml.
2. Test the badge on a Home Assistant instance before posting.
3. Post title: "Supervised off-peak e-bike charger (smart plug, 80% limit,
   peak pause)". Tags: automation, energy, switch, blueprint. If the composer
   shows one tag repeated after you reopen a draft, clear the tags and pick
   them again.
4. Use "first forum-post.md" for the opening post. It links to this README
   for the full guide. Before publishing, check the version and features
   against the blueprint available from the import badge.
   - Lead with the current version and omit the release history.
   - Keep each paragraph on one line. The forum shows every line break.
   - Use absolute links, because the forum does not load relative paths.
     Point images at raw.githubusercontent.com and other files at their
     github.com pages. The forum shows the images from there, so there is
     nothing to upload.
   - Never include vendor links. Keep product names as plain text.
   - Keep the draft under 30,000 characters, including Markdown. Link to
     ebike-charger.yaml on GitHub because the full YAML exceeds that limit.
   - New forum accounts can embed at most 5 images in a post.
5. When you update the blueprint, keep input names and selectors, give new
   inputs a default, and add a line under "Changelog".
-->

[![Open your Home Assistant instance and show the blueprint import dialog with a specific blueprint pre-filled.](https://my.home-assistant.io/badges/blueprint_import.svg)](https://my.home-assistant.io/redirect/blueprint_import/?blueprint_url=https%3A%2F%2Fgithub.com%2Fpaolo-arge-lf%2Fha-blueprints%2Fblob%2Fmain%2Febike-charger%2Febike-charger.yaml)

Charge an e-bike through a smart plug with power monitoring. The blueprint
shifts charging to off-peak hours, can stop at an estimated 80%, and
switches the plug off when the session ends. It retries shutoff until the
plug reports off, and notifies you if the plug does not confirm in time.

An optional companion dashboard fits on one phone screen. It shows the
charger status with live power, one Start/Stop button, the two charge
toggles, today's tariff as a colored 24-hour bar, the last session, and
6 hours of power. A Settings page holds the peak schedule and limits.

![The companion dashboard on a phone: charging, scheduled for off-peak, and the Settings page](images/overview.png)

> **Safety.** This automation is for convenience, not fire or battery
> protection. Use the bike maker's charger, charge only while someone is
> home and awake, and check that the plug actually switches off before
> leaving the battery unattended. Home Assistant cannot switch off a plug
> that is offline.

## Tested hardware

The blueprint works with any switch plus a power sensor in watts. It was
developed and tested with this pair:

| | Charger | Smart plug |
| --- | --- | --- |
| Product | [Lectric Battery Charger, 1 Pin](https://lectricebikes.com/products/charger) | [IKEA GRILLPLATS plug, smart](https://www.ikea.com/us/en/p/grillplats-plug-smart-70624740/) (706.247.40, type E2491-NA) |
| Input | 100–240 V AC, 50/60 Hz, 2.0 A | 120 V AC, 50/60 Hz |
| Output or rating | 54.6 V DC, 2.0 A, DC 2.1 connector | 1800 W / 15 A resistive, 300 W motor load |
| Notes | For Lectric bikes on its compatibility list (XP, XP Lite, and others). Its light turns green when charging is complete. | Matter over Thread, so it needs a Thread border router. Reports power, energy, voltage, and current. For indoor use from 0 to 40 °C (32 to 104 °F). |
| In Home Assistant | | A Matter device with a `switch`, a power `sensor` in W, and an energy `sensor` in kWh. The plug's **ON/OFF** button works as Start and Stop. |

The charger draws up to about 117 W from the wall, well inside the plug's
rating. Measured on this pair during supervised sessions:

| Stage | Power at the wall |
| --- | --- |
| Start | About 107–110 W within seconds of the relay switching on |
| Bulk charge | Rises slowly to 112–114 W over a few hours as the battery voltage climbs |
| Taper | Falls from about 114 W to about 30 W over the last half hour, then to under 1 W within seconds when the charger finishes |
| Standby or idle | 0–1 W |

Things this pair taught the blueprint:

- **Quiet meter.** The GRILLPLATS can stop sending power reports while
  the wattage holds steady. One session sat at exactly 108.1 W for 40
  minutes. Its energy counter keeps advancing about every 60 seconds under
  load, so select the **Energy sensor**. The default 90-second reading gap
  suits this cadence. The plug also goes quiet at the charger's 0.7 W
  standby draw once a charge finishes, so the blueprint treats a quiet
  meter below the completion wattage, with a still energy counter, as a
  finished charge.
- **Brief dropouts.** During one full charge, the plug sent no power or
  energy reports three times, for up to 4 minutes, while its wattage was
  changing. A 300-second **Stale reading cutoff** carried that session
  through. The default 120 seconds would have ended it 17 minutes early.
- **The 80% rule needs calibration.** The default condition, **At or
  above**, stops a session once the bulk-charge power climbs past the
  cutoff. Where 80% falls on that curve depends on the battery's age,
  temperature, and starting charge. A cutoff below the starting draw,
  such as 110 W here, stops a session within minutes. Measure a session
  and compare the cutoff with the bike's battery display before relying on
  it.
- **Power-on behavior.** Set the plug's **Power-on behavior** entity to
  **Off**, so the charger stays off when power returns after an outage.

## Features

- **Two charge targets.** A full charge ends when power drops below the
  completion level. The 80% target uses a battery percentage sensor if you
  have one. Otherwise it stops after the power stays at or above a cutoff
  wattage, or below it, for a set time.
- **Off-peak only, or any time.** With **Off-peak only** on, pressing
  Start during the peak window schedules the session to begin when
  off-peak pricing starts, with a notification when it does. A
  full-charge session stops when peak begins. An 80% session pauses for
  peak and resumes afterwards within its original deadline.
- **Works from the plug.** The plug's own button acts like the dashboard
  button: a press starts or schedules a session with the current toggles,
  and a press during a session stops it. A start that is blocked switches
  the plug back off. This needs a plug whose integration reports a local
  button press to Home Assistant as a switch change, as the GRILLPLATS
  does over Matter.
- **Fail-safe stops.** The session ends at its deadline, when power
  readings go stale, when no charging is detected after start, on a manual
  plug shutoff, or after a Home Assistant restart.
- **Confirmed shutoff.** The automation retries shutoff until the plug
  reports `off`, notifies you if it does not, and blocks new starts until
  it does. The Home Assistant alert clears once the plug confirms.
- **Session alerts.** When charging finishes or stops unexpectedly, the
  notification gives the reason and total charging time, excluding pauses.
- **Phone notifications.** Optional actions send the same alerts to your
  phone, and you pick which ones. Each automation keeps its own
  notifications, so two chargers do not overwrite each other's alerts.
- **Last session.** The dashboard shows the most recent plug-on interval,
  its duration, the power at shutoff, and the energy used. It skips brief
  relay toggles.
- **Logbook.** Each stop goes to the logbook with its reason and the last
  power reading, so you can see how a session ended after its trace is
  gone.

## Requirements

- Home Assistant 2024.10 or later, with the Logbook integration, which the
  default configuration includes.
- A smart plug with a switch and a power sensor in W. A cumulative energy
  sensor in kWh is optional, but needed for plugs that go quiet at a
  steady wattage, as many Matter and Zigbee plugs do. On such a plug, it
  also lets the blueprint tell a finished charge from a lost meter.
- The helpers below. The blueprint keeps its session state in them, so a
  session survives an automation reload, and the dashboard reads and sets
  them.

### Helpers

The blueprint needs 12 helpers. Create them one of two ways:

- **In the UI.** Create each one under **Settings → Devices & services →
  Helpers → Create helper**, using the table below. The names give the
  entity IDs the dashboard expects.
- **In one paste.** If you edit YAML, save [helpers.yaml](helpers.yaml) as
  `/config/packages/ebike_charger.yaml`, enable
  [packages](https://www.home-assistant.io/docs/configuration/packages/)
  in `configuration.yaml` if you have not already, and restart. It creates
  the same helpers with the same entity IDs. You can change their values in
  the UI but not their settings.

| Name | Type and options | Initial value |
| --- | --- | --- |
| Ebike Charger Start | Button | |
| Ebike Charger Stop | Button | |
| Ebike Charger Limit 80 | Toggle | On |
| Ebike Charger Off Peak Only | Toggle | On |
| Ebike Charger Peak Start | Date and/or time: **Time** | 4:00 PM |
| Ebike Charger Peak End | Date and/or time: **Time** | 9:00 PM |
| Ebike Charger Cutoff Watts | Number: 0–2000, step 5, unit `W`, **Input field** | 0 until you measure a session (0 disables the 80% wattage rule) |
| Ebike Charger Cutoff Condition (optional) | Dropdown with the options `At or above` and `Below` | At or above |
| Ebike Charger Cutoff Duration (optional) | Number: 1–60, step 1, unit `min`, **Input field** | 2 |
| Ebike Charger Max Runtime Minutes | Number: 15–1440, step 15, unit `min`, **Input field** | 720 (12 hours) |
| Ebike Charger Session | Text: maximum length **255** | |
| Ebike Charger Display | Text: maximum length **255** | |

Either way, a new toggle starts off, a new time starts at 00:00, and a new
number starts at its minimum. Set the initial values afterwards from each
helper's dialog, or from the dashboard and its Settings page.

## Install

1. Create the helpers above, in the UI or with `helpers.yaml`.
2. Select the **Import blueprint** badge at the top, or go to **Settings →
   Automations & scenes → Blueprints → Import blueprint** and paste the
   blueprint URL.
3. Select **Supervised off-peak e-bike charger → Create automation**, and
   pick the plug and its sensors, and set **Peak days** for your tariff.
   The collapsed **Helpers** section is already filled in with the entity
   IDs from the table above. Expand it only if you named a helper
   differently. If you skipped the two optional cutoff helpers, leave their
   inputs as they are: the 80% rule then uses **At or above** and the
   cutoff time under **Power detection and timing**. Leave **Power
   detection and timing** and **Battery sensor** at their defaults for now.
   Save it as **E-bike charger**.

   ![The automation editor: the plug, peak days, and phone notifications up front, with Helpers, timing, and the battery sensor collapsed](images/blueprint-inputs.png)

4. Optionally, add actions under **Phone notifications**. See **Phone
   notifications** below.
5. Optionally, add the dashboard. See **Dashboard** below.
6. Run a supervised test. Turn **Stop at 80%** and **Off-peak only** off and
   press **Start charging**. Watch the power through startup, steady
   charging, taper, and idle, and check that the plug switches off when
   the session ends. If you use the 80% wattage rule, set its cutoff from
   that test.

Only one automation may use a given pair of text helpers.

## Phone notifications

The automation always creates a Home Assistant notification for three
events. Each title starts with the automation's name.

| Event | `notification_kind` | When |
| --- | --- | --- |
| **Shutoff unconfirmed** | `check_relay` | The plug did not report `off` after a stop. Skipped if it reports `off` before the alert goes out. The Home Assistant notification clears when it does; a phone notification stays. |
| **Charging finished** or **Charging stopped** | `session_ended` | A session reached its target or ended unexpectedly, such as after a restart, stale readings, or peak pricing. The message gives the reason and total charging time. |
| **Scheduled charging started** | `scheduled_start` | A scheduled session starts when peak pricing ends. If the charger is idle, the rate change sends no notification. |

**Charging time** adds up the intervals from when the plug confirms `on`
until the automation requests a pause or stop, or the plug switches off
earlier. It includes time at low or zero power and excludes scheduled
waits and pauses.

For example, if the plug runs for 30 minutes before a peak pause and
15 minutes after it, the notification reports **45 minutes**. The
dashboard's **Last session** shows the final **15 minutes**. If the
session deadline expires during the pause, **Charging stopped** reports
only the first **30 minutes**.

To also get notifications on your phone, add an action under
**Phone notifications → Notification actions**. For the
Home Assistant Companion app:

```yaml
- action: notify.mobile_app_your_phone
  data:
    title: "{{ notification_title }}"
    message: "{{ notification_message }}"
```

**Run them for** picks which events also run your actions. Use
`notification_kind` in actions that treat the events differently. For
example, an iPhone can make the shutoff alert break through Focus:

```yaml
- action: notify.mobile_app_your_phone
  data:
    title: "{{ notification_title }}"
    message: "{{ notification_message }}"
    data:
      push:
        interruption-level: "{{ 'time-sensitive' if notification_kind == 'check_relay' else 'active' }}"
```

Keep the actions quick, without waits or delays. They run at the end of the
charger's control loop, after the relay and session updates, so a slow
action delays the next check.

## Dashboard

[dashboard.yaml](dashboard.yaml) is a two-column Sections dashboard that
becomes one column on a phone.

![The dashboard on a desktop browser, with a start scheduled for off-peak](images/dashboard-desktop.png)

1. Go to **Settings → Dashboards → Add dashboard → New dashboard from
   scratch**. Name it **E-bike Charger** so its URL is `/e-bike-charger`.
2. Open it, select the pencil, then **⋮ → Raw configuration editor**.
   Replace the contents with `dashboard.yaml` and save.
3. Point it at your plug. Either rename your plug's entities to the IDs
   the dashboard uses, under **Settings → Entities**, or replace these
   IDs in the YAML:

   | In the YAML | Your plug's |
   | --- | --- |
   | `switch.ebike_charger_plug` | switch |
   | `sensor.ebike_charger_plug_power` | power sensor in W |
   | `sensor.ebike_charger_plug_energy` | energy sensor in kWh |

4. If you skipped the optional cutoff helpers, delete their two rows under
   **80% cutoff** on the Settings view. If your dashboard's URL is not
   `/e-bike-charger`, change the gear's `navigation_path`.

The gear opens **Settings**: the peak schedule with the same tariff bar,
the 80% cutoff (**Stop when power is**, **Watts**, **For**), and the
session time limit. The tariff bar draws 48 half-hour blocks, green for
off-peak and red for peak, with a ▴ for now. A peak time that is not on the
half hour rounds to the nearest block, and the banner above it gives the
exact times.

## Using it

Set **Stop at 80%** and **Off-peak only**, then press **Start charging**.
The automation reads both toggles, checks that the plug is off and the
settings are valid, and turns the plug on. A power reading above 10 W
confirms charging. Every power report or energy change keeps the session
fresh, and the session ends at the first stop condition.

| Toggles | What Start does |
| --- | --- |
| Both off | Charges now, to full, even during peak. |
| **Stop at 80%** on | Charges now and stops at the 80% estimate. |
| **Off-peak only** on | Charges to full off-peak. During peak, Start schedules the session for peak end. Peak start ends it. |
| Both on | Charges to 80% off-peak. Peak pauses the session, which resumes after peak within its original deadline. |

The peak times use Home Assistant's local time. An end earlier than the
start means the window crosses midnight, and it counts as the day it
starts: a Friday 10 PM–2 AM window ends on Saturday morning. The blueprint's
**Peak days** input picks the days that have a peak window.

The button changes with the state: **Schedule for off-peak** during peak,
**Cancel scheduled start** while a start is scheduled, and **Stop charging**
while a session is active, paused, or waiting for shutoff. Turning
**Off-peak only** off cancels a scheduled start or a peak-pause resume.

A Home Assistant restart ends any session and switches the plug off, and
you get a **Charging stopped** notification. An automation reload keeps
the session and its deadlines.

Who can do what:

- **Start** needs a person: the dashboard, the Companion app, a voice
  assistant, or the plug's own button. A **Start** press from another
  automation or script is ignored, so nothing starts charging while no one
  is around.
- **Stop** works from anywhere. To end charging at bedtime or when everyone
  leaves, press **Ebike Charger Stop** from that automation
  (`input_button.press`).
- **The plug's switch** is the charger's. Turning it on from Home Assistant
  directly, not with **Start**, gets it switched back off.

## Before regular use

Work through this list once, with the bike's charger plugged in and someone
watching:

1. The plug's rating covers the charger's input, and the plug's
   **Power-on behavior** is **Off**.
2. **Peak start**, **Peak end**, and **Peak days** match your tariff.
3. The 80% cutoff is **0 W**, or a value you checked against the bike's
   battery display. See **Tuning**.
4. **Stop** works: start a session, press **Stop charging**, and check that
   the plug reports `off` within a few seconds.
5. A full charge ends on its own: the session stops with **Charge
   complete**, the plug switches off, and you get **Charging finished**.
6. If you enabled phone notifications for **Charging finished or stopped**,
   check that **Charging finished** also reached your phone in step 5.
7. The session time limit suits the charger and battery instructions.

## Tuning

The **Power detection and timing** section is collapsed. Its defaults
suit a charger that draws more than 10 W and a meter that reports at least
every 60 seconds.

| Input | Default | Change it when |
| --- | --- | --- |
| Charging detected above | 10 W | Your charger's standby draw is above 10 W. |
| Startup grace period | 0 s | The charger reads high or noisy for a few seconds after power-on. |
| Startup timeout | 30 s | The charger takes longer to start drawing. It must exceed grace plus confirmation time. |
| Charge complete below / after | 3 W / 120 s | Your charger's standby draw is above 3 W. |
| Reading gap reset | 90 s | Your meter reports less often than every 60 s. Keep it above the reporting interval. |
| Stale reading cutoff | 120 s | Your meter drops off briefly; 300 s suits the GRILLPLATS. Keep it above the reading gap. A full charge on a quiet meter is detected at this cutoff. |
| Relay confirmation timeout | 15 s | The plug is slow to report a switch change. |

To calibrate the 80% wattage rule, run a supervised full charge and note
the power when the bike's display reaches 80%. Use **At or above** for a
charger whose power rises as the battery fills, as the Lectric's does.
Use **Below** only for a charger whose power falls as the battery fills,
and check its startup draw first.

If the bike or its battery reports its charge in Home Assistant, set it
under **Battery sensor**. It replaces the wattage rule for 80% sessions.

## Troubleshooting

- **Start does nothing.** A press from another automation or script is
  ignored by design. Otherwise read the status line on the dashboard, or
  the `status` in the **Ebike Charger Session** helper. Common reasons: the
  maximum runtime is not set, the text helpers' maximum length is not 255,
  the plug is not reporting `off`, the power sensor is not in W, or the
  80% rule has no cutoff and no battery sensor.
- **A session stops with "Power telemetry stale".** The meter went quiet
  for longer than the stale cutoff. Select the energy sensor, or raise the
  reading gap and stale cutoff above the meter's reporting interval. If the
  plug drops off its network now and then, raise the stale cutoff to cover
  the longest gap. If it happens right after the charger finishes, select
  the energy sensor: without it, a quiet meter cannot be told from a
  finished charge.
- **An 80% session stops right after it starts.** The cutoff is below the
  charger's starting draw. Raise it, or set it to 0 W to turn the rule off.
- **"Shutoff unconfirmed" notification.** The plug did not report `off`.
  Check it in person. Starts stay blocked until it reports `off`. If the
  Home Assistant notification has cleared, the plug confirmed `off` later.
- **No notification on the phone.** Check that the event is selected under
  **Run them for**, then open the automation's latest trace with a
  notification and look for an error in your action.
- **The plug switches back off when turned on from Home Assistant.** Use
  **Start**, or the plug's own button, to charge.
- **The automation's traces show many runs every 5 seconds.** That is the
  watchdog that enforces the deadlines and stale cutoffs. Runs while no
  session is active stop at the condition and change nothing. Open a trace
  soon after the event you want to inspect: Home Assistant keeps only the
  last 25. For an older stop, the automation's logbook entry gives the
  reason and the last power reading.
- **"Maximum number of runs exceeded" warnings in the log.** More than 25 runs were queued,
  so Home Assistant dropped some. A slow phone notification action is the
  usual cause. Remove any waits or delays from it.

## Changelog

- **1.2.2**
  - **Charging finished** and **Charging stopped** now include total
    charging time across all plug-on intervals. Scheduled waits and
    peak pauses are excluded.
  - Removed the **Off-peak pricing started** reminder from Home Assistant
    and phone notifications. **Scheduled charging started** still alerts
    you when a scheduled session begins.
- **1.2.1**
  - A full charge on a plug that stops reporting a steady low reading,
    such as the GRILLPLATS, now ends with **Charging finished** at the
    stale cutoff. The last reading must be below the completion wattage,
    and the energy counter must have stayed still for the completion time.
    Before, it ended with **Charging stopped: Power telemetry stale**.
  - A **Shutoff unconfirmed** alert is skipped when the plug reports `off`
    while the automation is retrying, and the Home Assistant alert clears
    when the plug confirms `off` later.
  - Each stop goes to the logbook with its reason and the last power
    reading.
- **1.2**
  - The optional cutoff condition and duration inputs also default to the
    helper table's entity IDs, so the dashboard's **Stop when power is** and
    **For** settings take effect without extra setup. An optional helper
    that does not exist falls back to the built-in setting.
  - **Stop** accepts presses from other automations and scripts, so a
    bedtime or leaving-home routine can end charging. **Start** still needs
    a person.
  - New **Charging finished** and **Charging stopped** notifications.
  - The helpers move into one collapsed **Helpers** section, so the editor
    shows only the plug, peak days, and phone notifications up front.
  - Home Assistant logs a warning when it drops a queued run.
  - A **Before regular use** checklist.
- **1.1** The required helper inputs default to the entity IDs in the
  helper table, so the automation editor fills them in.
- **1.0** First public release.

## YAML

The full blueprint is [ebike-charger.yaml](ebike-charger.yaml).
