# E-bike charger automation PRD

## Goal

Use Home Assistant to shift supervised e-bike charging to off-peak hours and
turn off the charger when a session ends. Use the bike manufacturer's approved
charger and follow its charging instructions. Start charging only while someone
can remain home and awake for the session.

## Schedule and controls

- Set peak start and end on the dashboard. The time-only helpers
  `input_datetime.ebike_charger_peak_start` and
  `input_datetime.ebike_charger_peak_end` use Home Assistant's local time.
  The default peak interval begins at 4:00 p.m. and ends at 9:00 p.m.
  Verify the schedule and eligible days against the actual utility tariff
  before using off-peak charging.
- An end time earlier than the start time spans midnight. The whole
  window uses the weekday on which it starts.
- Missing peak times or equal start and end times block starts with **Charge
  only during Off-Peak** enabled. With that toggle off, **Start charging**
  requests immediate relay-on for either charge target once the normal
  checks pass.
- A Start request with **Charge only during Off-Peak** on, made during peak
  hours, schedules the session instead of starting it. Run the same checks
  as an immediate start, except the peak check. At peak end, start the
  session in the requested mode with a fresh deadline and notify the
  operator that scheduled charging has started. Stop, turning Off-Peak
  off, a Home Assistant restart, invalid settings, or a relay that is not
  confirmed `off` cancels the scheduled start. A relay turned on while a
  start is scheduled is switched off. Show the scheduled start time on the
  dashboard with a Stop button that cancels it.
- The plug's own button works like the dashboard's Start/Stop button.
  Recognize a press as a relay change from `off` to `on` whose context has
  no user and no parent, which Home Assistant commands always have. A press
  while idle is a Start request with the current toggles. The relay is
  already on, so a start that passes the checks adopts it as the relay-on
  confirmation. A blocked start turns the relay back off and shows the
  reason. During peak with Off-Peak on, the press turns the relay off and
  schedules the session. The scheduled start then waits for `off` until the
  switch confirmation timeout. A press while paused or scheduled works like
  Stop. A press that turns the relay off during charging ends the session
  as a manual plug shutoff.
- When peak pricing ends and the charger is idle, leave the relay off
  and send no notification.
- Supervision is a household rule. Press a start button only while home and
  awake and able to supervise. Stop the session before leaving or going to
  sleep, including during a peak pause. The charging controls tell the
  operator that an 80% off-peak session can resume automatically. Home Assistant does not
  check occupancy or wakefulness.
- **Stop charging** cancels the session immediately. A manual plug shutoff
  also ends it. Require a fresh start after either action.
- Accept a Start press only from a person: one whose context has a user,
  such as the dashboard, the Companion app, or a voice assistant. Ignore a
  Start press from another automation or script. Accept a Stop press from
  any source, so other automations can end charging. A helper reload or a
  restart, where the button's previous state is missing or `unavailable`,
  is not a press.
- With no session, switch off a relay that Home Assistant turned on
  directly. Only **Start** or the plug's own button begins a session.
- With Off-Peak on and the 80% toggle off, a full-charge session starts
  outside peak hours and stops when peak pricing takes effect.
- With both toggles on, a session starts outside peak hours and applies the 80%
  stop rule. If peak begins during the session, request shutoff. Once shutoff
  is confirmed, wait until the schedule becomes off-peak and start drawing
  again under the original deadline, with fresh startup and cutoff checks.
  Manual stop, a restart, expiry, or a failed shutoff cancels the resume.
- With Off-Peak off, both targets can start or continue through peak hours.
  A fresh power reading above 10 W after relay-on confirms draw. Leaving
  **Stop charging at 80%** off skips the automation's 80% cutoff. Charger and
  BMS hardware limits still apply.
- The toggles are initially on. Read both when accepting a new Start request.
  They apply to the next start, except that turning Off-Peak off during a
  pause cancels the scheduled resume and allows a fresh Start at any rate.
  The toggle itself leaves the relay off. A direct immediate-mode request
  can also replace a paused session once shutoff is confirmed.
- Both 80% modes use a verified BMS when configured. If that signal is
  unavailable or already at the target, leave the plug off. With no BMS
  configured, require a valid cutoff from
  `input_number.ebike_charger_cutoff_watts`. Setting it to 0 W disables the
  wattage-based rule. When the optional condition
  (`input_select.ebike_charger_cutoff_condition`) or duration
  (`input_number.ebike_charger_cutoff_duration`, in minutes) helper exists,
  it must also be valid, or the rule counts as unavailable. A selected
  optional helper that does not exist counts as not configured. An unverified cutoff is for a supervised test only.
  If neither source is configured, leave the plug off. Manual stop, faults,
  the startup no-charge check, charge completion, and the session deadline
  apply to all four modes.
- Accept a start only when the maximum runtime is valid, no session is starting or drawing power,
  shutoff is confirmed, and the plug reports `off`. An unavailable or invalid
  runtime blocks starts. Process simultaneous requests so at most
  one starts a session. While active, reject repeated Start requests
  before writing session state or issuing a relay command. Show **Charging
  already in progress** as dashboard status derived from the active session.
  Repeated taps reuse that status without sending a notification per tap.
  Keep the original mode, timestamps, deadlines, and dwell state. A button
  helper's press timestamp is separate from the persisted session clock.

## Dashboard

- Design the main view for a phone first: on a 360 px wide screen, the
  daily controls, the tariff schedule, the last session, and the power chart
  fit on one screen. On a wider screen, the view shows two columns. The
  first column holds the daily controls: the charger status with live
  power, one Start/Stop button, the **Stop at 80%** and **Off-peak only**
  toggles, and the supervision reminder. The second column holds the tariff
  schedule, the last session, and the power chart. On a phone, the second
  column follows the first.
- Keep rarely changed settings on a **Settings** subview headed **E-bike
  charger settings**, opened from a gear in the main view's heading: the
  peak schedule, the 80% cutoff, and the session time limit, with no notes
  below the settings. Show each limit's unit after its value. Below the peak
  times, note that with **Off-peak only** on, a start during peak waits for
  off-peak and turning it off cancels a scheduled start or resume. Show the
  80% cutoff as **Stop when power is** (At or above or Below), the wattage
  with **0 = off** in its label, and **For** (minutes). At 0 W, hide the
  condition and duration and show the cutoff as **Disabled**. Give each
  group the same layout: a **Peak schedule**, **80% cutoff**, or **Session**
  heading, then its content. Under **Peak schedule**, show the tariff
  banner, bar, and legend, then a card with the **Start** and **End** times
  and the note, so edits show their effect. Under **Session**, follow the
  card with a muted line giving the limit in hours and minutes, such as
  **Each session stops after 12 h**.
- Plot recorded charger power in watts against local time for the previous
  6 hours, which covers a typical evening session. Hide the chart legend,
  because the status already shows live power. Fix the scale at 0–150 W,
  extending it only when a reading exceeds 150 W, so standby readings of
  about 1 W stay flat and do not look like charging.
- Under **Last session**, use two lines. After a confirmed OFF, show
  **Ended** with the elapsed time since OFF, the ON–OFF clock times without
  seconds, and the duration; then **Used** with the energy and the power at
  shutoff. While the relay is on after a confirmed ON, show **Started** with
  the ON time and the duration marked **so far**, then the energy used so
  far. Show the date only when a time is not today: **Yesterday** or the
  weekday and date. Keep the timestamps across sessions and reloads. An
  unknown or unavailable relay report alone never creates a timestamp. Show
  **No recorded session** when no ON or OFF transition is recorded.
- Skip brief relay toggles in **Last session**. A finished session that
  lasted under 15 seconds or used 0 Wh does not replace the last real
  one. When the relay turns on, the automation saves the session that just
  ended if it lasted at least 15 seconds and used energy (or its energy is
  unknown). Save its ON and OFF times, its watt-hours, and its power at
  shutoff. The dashboard shows that saved session while the newest
  finished session is brief. A running session always shows.
- Show the power at shutoff to one decimal place using the last eligible
  wattage while the relay was on or when the automation first requested
  shutoff. Freeze that reading during shutoff retries and save it with the
  confirmed OFF transition. Omit it when the transition has no saved
  measurement.
- Show the energy used in watt-hours as the plug's cumulative energy now
  minus the reading saved with the last confirmed ON. The counter is idle
  while the relay is off, so late meter reports after shutoff still count.
  Show **energy not recorded** when the ON reading is missing or the counter
  went backwards.
- Show the current rate with the peak window in parentheses, such as
  **Now: Peak (11:55 AM–9:05 PM)** or **Now: Off-peak (peak 4–9 PM)**.
  Reserve the amber alert style for a live peak rate. Then show a one-row
  24-hour tariff schedule for today using the same editable peak times as
  the automation and its configured eligible days. Draw the bar as an SVG
  image at the full width of the banner, at any screen width. Use 48
  evenly spaced half-hour blocks, each showing the rate at its midpoint,
  green for off-peak and red for peak. The banner states the current rate
  in words. Replace the current block with a ▴ triangle in that block's
  color, one block wide, to mark now. Under the bar, label its left edge,
  center, and right edge **12 AM**, **noon**, and **12 AM** in plain gray
  text. Put the legend (▪ Off-peak · ▪ Peak · ▴ Now) on its own line
  below.
  Use the 12-hour clock, with minutes or seconds only when they are not
  zero.
- Show one Start/Stop button below the charger status, based on session and
  relay state, with the two toggles below it. While idle with **Off-peak
  only** on during peak, label it **Schedule for off-peak** with the peak
  end time, because a press schedules the session. While a start is
  scheduled, label it **Cancel scheduled start** with the start time; a
  press cancels it. Keep the supervision reminder visible below the toggles in
  every state as a muted gray info line, because it applies before a start.
  Keep alert styling for live conditions. Show one line while no session is active. While a
  session is scheduled, starting, charging, paused, or stopping, or the
  relay is on, add that scheduled and paused sessions start on their own.
- Let the operator edit the **80% cutoff wattage**, condition, and duration
  in Settings. The wattage helper allows 0 to 2000 W in 5 W steps, and the
  duration helper allows 1 to 60 minutes with a default of 2. Keep them
  exact number entries. Use the wattage stop rule only when no BMS is
  configured. Changing any of the three during a wattage-based session
  restarts the dwell.
- Let the operator edit **Session time limit**, in minutes, using
  `input_number.ebike_charger_max_runtime_minutes` in Settings. The default
  is 720 minutes (12 hours), and the allowed range is 15 to 1440 minutes in
  15-minute steps. Use the charger
  and battery instructions to choose a runtime.
- Indicate charging after the relay and sustained charging draw are confirmed.
  If the plug is on and charging cannot be confirmed, show that state explicitly.
  Show the session status, a pending shutoff, or a peak pause as applicable.

## Blueprint inputs

- Default every helper input, required and optional, to the entity ID that
  the helper table and `helpers.yaml` create, so the automation editor
  fills them in and the dashboard's settings take effect.
- Treat an optional cutoff condition or duration helper that does not exist
  as not configured: the wattage rule falls back to **At or above** and the
  built-in duration. One that exists but is unavailable or invalid makes
  the rule unavailable, as above.
- A required helper that does not exist gets no special handling: the start
  checks above apply as for any unavailable helper.
- Group the helper inputs in one collapsed **Helpers** section after the
  plug, tariff, and notification inputs, so the editor opens with only the
  choices each user makes. Every input in a collapsed section has a
  default.
- Queue up to 25 runs and log a warning when a run is dropped, so a stuck
  action never discards a Stop press silently.

## Device mapping and verification

1. Map the charger plug to the exact `switch.*` relay and `sensor.*`
   measurement IDs in Home Assistant. Verify that the sensor has device class
   `power`, reports in `W`, and supplies a timestamp that advances with each
   fresh measurement even if the wattage is unchanged. Prefer a measurement
   timestamp from the device or integration. Use Home Assistant's
   `last_reported` if testing confirms that the integration writes each
   fresh measurement. Use `last_updated` only if testing confirms it
   advances for every fresh measurement and unrelated updates cannot advance
   it. `last_changed` alone cannot establish freshness for unchanged watts.
   For a plug that goes quiet at steady watts, such as the IKEA GRILLPLATS,
   map its cumulative energy sensor as an additional telemetry source. After a fresh wattage reading confirms draw,
   an actual change in cumulative kWh confirms a live meter while the
   reported wattage remains at least 3 W. A counter that stays still after
   a reading below 3 W confirms a finished charge at the stale cutoff. The
   latest reported watts still provide the cutoff value. Verify the
   reporting behavior under load and after the charger finishes.
2. Verify that `on` and `off` reflect the relay position. Treat `unknown` and
   `unavailable` as unconfirmed and block starts. Confirm that the plug is
   rated for the charger load. Verify relay behavior after a power outage and
   configure power restoration to `off` where supported.
3. Measure startup, steady charging, taper, and idle during supervised sessions.
   Record the startup grace period, draw confirmation duration, startup timeout,
   telemetry limits, and switch confirmation timeout.
4. Verify that the bike or BMS reports battery percentage or an official 80%
   charge-limit signal. Record the entity and stale-data cutoff. If there is
   no verified BMS signal, validate the dashboard cutoff with supervised
   measurements against independently verified 80% SOC before regular use.
   A cutoff below the charger's usual draw stops a session shortly after it
   starts, at a battery level other than 80%. The tested Lectric charger
   draws 107–117 W, so a 110–112 W cutoff needs this validation.

## Power measurement and stop rules

| Stop reason          | Applies to          | Condition                                                                                                                                                                                                                                          |
| -------------------- | ------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Manual stop          | All sessions        | The user cancels or the plug is switched off.                                                                                                                                                                                                      |
| Fault or timeout | All sessions | Required telemetry reaches its stale cutoff, the relay is `unknown` or `unavailable` during charging, a relay command cannot be confirmed in time, or the absolute session deadline is reached. Battery telemetry is required for 80% sessions configured to use a BMS. |
| No charging detected | All sessions        | The session reaches the startup timeout with valid power telemetry and has yet to establish sustained charging draw. If power telemetry is invalid at that deadline, report a telemetry fault.                                                     |
| Charge complete      | All sessions        | After sustained draw has been established, valid fresh measurements stay below **3 W for two continuous minutes**. A meter that goes quiet after a reading below 3 W completes at the stale cutoff instead, if the cumulative energy counter has not changed for two minutes. Validate this power-based estimate with supervised measurements. |
| Peak pricing | Both off-peak modes | An active 100% session ends at peak start. An active 80% session pauses once shutoff is confirmed and resumes in off-peak hours if the original deadline and start checks permit. |
| 80% target | Both 80% modes | The configured BMS confirms the 80% target. Without a BMS, the reported wattage stays past the dashboard's cutoff (at or above by default, or below) for the configured duration with continuing meter updates. |

Stop rules take precedence over start requests. Use confirmed relay `on` as
the shared time origin for both startup intervals. Start draw evaluation at
`relay_on_at + startup_grace_period` and use a fresh reading above 10 W to
confirm the charger has started drawing power. The startup deadline is
`relay_on_at + startup_timeout`. Require `startup_timeout > startup_grace_period`
and leave enough time between those points to establish sustained draw. The
10 W draw confirmation is independent of the calibrated 80% cutoff.

Configure two intervals from the sensor's observed reporting cadence. The
**dwell reset interval** resets pending dwell when the gap between valid meter
reports reaches it. The **stale cutoff** is a longer interval that ends
the session. Set the reset interval above the meter's usual cadence, or
pending dwell never reaches its duration: the defaults are 90 seconds and
120 seconds for meters that report every 60 seconds. Measure both from the
last valid report, or from confirmed relay `on` until the first valid power
report. Check the selected timestamp even
when the reported wattage stays constant. Advance freshness only on a valid
measurement with a timestamp newer than the last accepted one. Re-reading a
cached value or receiving an out-of-order report leaves freshness unchanged.

- A reading at or above 3 W resets the low-power dwell. An invalid reading
  or a gap reaching the dwell reset interval also resets any pending power
  dwell. Resume counting from the next valid qualifying measurement. A gap
  shorter than the stale cutoff alone leaves the session running while its
  other stop rules remain in effect. Confirm completion with a fresh low-power
  measurement at least two minutes after the dwell began.
- For a wattage-based 80% session, count dwell separately from startup and
  completion. With **At or above**, a reading at or above the cutoff
  qualifies, so an exact 112 W reading qualifies at a 112 W cutoff. With
  **Below**, a reading below the cutoff and at or above the completion level
  qualifies; a lower reading follows the completion rule instead. A reading
  that does not qualify, an invalid reading, a pause, or a reporting gap
  that reaches the reset interval clears the dwell. Confirm the cutoff with
  a new meter update at or after the configured duration (default 120
  seconds) while the wattage qualifies. **Below** suits only a charger whose
  power falls as the battery fills; check its startup draw first, because a
  slow ramp-up could also qualify.
- Once the time without valid telemetry reaches the stale cutoff, end the
  session as a fault even if no new sensor event arrives. The exception is a
  meter that stops reporting a steady low reading: if sustained draw was
  established, the last valid reading is below the completion level, at
  least the completion time has passed since it, and the energy counter
  has not changed for the completion time, end the session as charge
  complete. Without an energy sensor, it stays a fault. During a BMS-based
  80% session, reaching the battery signal's own validated stale cutoff ends
  the session with a **Battery telemetry stale** fault and requests shutoff.
  This rule still applies when a wattage reference exists. Any later full-charge
  session requires confirmed `off` and a new manual start. Invalid reports do
  not renew freshness. A report arriving at or after a cutoff cannot revive
  the session.

## Shutoff and recovery

- Persist the accepted start time until the relay confirms `on`. Then keep
  the relay-on time and the accumulated duration of previous charging
  intervals. Preserve the mode, absolute startup and stop deadlines, last
  valid telemetry timestamps, and whether sustained draw was established.
  Set the stop deadline from the maximum runtime configured when the
  automation accepts the start. Confirm `on`
  within the switch confirmation timeout. If confirmation fails, end the
  session as a fault and use the shutoff procedure.
- **Automation reload** keeps an active session and its original deadlines.
  On the first check after reload, apply any stop rule already due, including
  peak pricing for an off-peak session and the stale cutoff. If the session
  can continue, reset pending power dwell and count again from fresh reports.
  Evaluate the current reading even when it has already crossed a threshold.
  Home Assistant's numeric-state `for` timers reset on reload.
- **Home Assistant Core restart** ends any interrupted session and checks for
  `off`. Request shutoff if the relay is on or its state is unconfirmed.
  Require a fresh manual start after `off` is confirmed. A restart never
  resumes the interrupted charge.
- On stop, request plug shutoff and wait for `off` within the switch
  confirmation timeout. Record the reason. If the state is still `on`,
  `unknown`, or `unavailable`, alert the user to check the plug in person,
  recheck when it reconnects, and retry shutoff every 15 seconds while it
  reports `on`. Block further starts until the relay reports `off`. Home Assistant cannot
  guarantee shutoff while the controller or plug is offline.
- Skip the alert if the relay reports `off` by the time it would be sent,
  such as after a retry that succeeded in the same run. When `off` is
  confirmed after an alert, dismiss the Home Assistant alert.

## Notifications

- Create a Home Assistant notification for an unconfirmed shutoff, a
  session that ends without the user stopping it, or a scheduled session
  that starts. Start each title with the automation's name. Give each
  event its own notification ID based on the automation's entity ID so
  two chargers keep separate notifications.
- Send a session-end notice when a starting, charging, paused, or
  scheduled session ends. Title it **Charging finished** for charge
  complete and the 80% target, and **Charging stopped** otherwise, with the
  reason and total charging time in the message. Skip it for Stop, a plug
  shutoff, a cancelled scheduled start or peak pause, and a pause for peak
  pricing.
- Sum the time from each confirmed relay-on to the pause or stop request,
  ending the interval earlier if the relay has already left `on`. Exclude
  scheduled waiting, relay-on confirmation delays and paused time. Keep
  milliseconds across automatic resumes and round down to whole seconds
  once for the notification. A new session starts at zero.
- Optionally run user-supplied notification actions after the Home
  Assistant notification, for the events the user selects (all three by
  default). Give the actions `notification_kind`, `notification_title`, and
  `notification_message`. Notify last in a run, after relay commands,
  session state, and dashboard updates, so a slow or failing action cannot
  delay or skip them.
- Write each stop to the logbook under the automation, with the reason and,
  for a charging session, the last power reading and its age. Traces do not
  last long enough: the 5-second watchdog fills the 25 stored traces in
  about two minutes.

## Acceptance tests

Leave the plug off while testing tariff edits. Move the peak window to
include the current time, then move it away to verify both dashboard rate
indicators. Exercise session and cutoff behavior with isolated simulated
inputs. Restore the original peak times and cutoff and verify that the
dashboard reflects them.

| Scenario                                          | Expected behavior                                                                                                                                                                                                                                                                                                                               |
| ------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 3:59 p.m., 4:00 p.m., 8:59:59 p.m., and 9:00 p.m. | A new off-peak request starts at 3:59 and 9:00, and is scheduled at 4:00 and 8:59:59. At 4:00 the off-peak modes request relay-off. At 9:00 a scheduled start begins with a fresh deadline, and an 80% session with confirmed shutoff and time left on its original deadline resumes. |
| Scheduled start | At 8:15 p.m. with both toggles on, **Start charging** leaves the relay off and shows **Scheduled** with a 9:00 p.m. start. Before the press, the button reads **Schedule for off-peak · 9:00 PM**; afterwards it reads **Cancel scheduled start · 9:00 PM**. Repeated Start presses change nothing. At 9:00 the relay turns on in 80% mode with a 720-minute deadline counted from 9:00, and a notification says scheduled charging started. Stop, turning Off-Peak off, or a restart before 9:00 cancels it and leaves the relay off. |
| Charging time in session alerts | A scheduled wait followed by 30 minutes on, a peak pause, and 15 minutes on gives 45 minutes in **Charging finished** or **Charging stopped**. A deadline during the pause gives 30 minutes. A failed first relay-on gives 0 seconds. An automation reload preserves the total. |
| Stop, deadline, or restart during a peak pause | Each ends the paused session. When peak pricing ends, the plug stays off and no notification is sent. A paused session is never resumed by a new peak-time request. |
| Relay shutoff unconfirmed during peak | Retry and alert as for any failed shutoff. Even if the relay later confirms `off`, the interrupted session stays cancelled. |
| Plug button | With the relay off and no session, a press at the plug off-peak starts a session in the selected mode and the dashboard shows **Stop charging**. During peak with both toggles on, the plug turns back off and the dashboard shows **Scheduled**. With a blocked start, such as a 0 W cutoff and no BMS, the plug turns back off and the status shows the reason. A press while paused or scheduled ends the session, and a press during charging ends it as a plug shutoff. A relay change sent by Home Assistant is not treated as a press. |
| Rapid or repeated start requests | Simultaneous requests issue one relay-on command and create one session. The dashboard switches to **Stop charging**. A repeated Start request leaves the session state and deadline intact. |
| Unplugged or already-full bike                    | Valid power readings with no sustained draw cause shutoff at the startup timeout and report no charging detected in either full-charge mode or saver mode.                                                                                                                                                                                      |
| Startup grace and deadline                        | With a 30-second grace period and a 120-second timeout, sustained-draw evaluation begins 30 seconds after confirmed `on`. With valid telemetry and no sustained draw, shutoff is requested 120 seconds after confirmed `on`. A timeout at or below the grace period fails configuration validation.                                             |
| Brief power dip or sustained low draw             | A brief dip keeps the session running. A fresh reading at 3 W resets the low-power dwell. Valid low draw for the entire dwell after sustained charging ends the session.                                                                                                                                                                        |
| Immediate supervised full charge | With both toggles off, settings valid, and the relay off, **Start charging** requests relay-on immediately, including during peak hours. A new report above 10 W confirms draw. A stale or pre-start report does not count. |
| 80% input available or absent | A fresh configured BMS stops both 80% modes at the verified target. An unavailable configured BMS or an already-met target blocks the start. Without a BMS, an explicit wattage cutoff is required for either 80% start and must be calibrated before regular use. |
| Wattage-based 80% dwell | A fresh 112 W report starts the dwell at a 112 W cutoff. Another qualifying report at 119 seconds keeps the relay on. A qualifying report at or after 120 seconds requests shutoff. A 107 W reading, a cutoff, condition, or duration edit, a pause, invalid telemetry, or a report gap at the reset interval clears the dwell. |
| Below cutoff condition | With **Below** and a 110 W cutoff for 2 minutes, readings of 100 W for 2 minutes request shutoff. A 115 W reading clears the dwell. A reading under the completion level follows the completion rule. With the condition helper unavailable, an 80% start is blocked and an active wattage-based session ends. |
| Immediate charging during or across peak | With Off-Peak off, both targets can start during peak or continue across 4:00. The 80% toggle determines whether the 80% cutoff applies. The common stop rules still apply. |
| Switch to immediate charging during a peak pause | Turning Off-Peak off cancels the pause and brings back **Start charging** while the relay is off. Pressing Start immediately uses the selected target. The old timer produces no later start. |
| Maximum runtime setting | The dashboard defaults to 720 minutes (12 hours) and accepts 15 to 1440 minutes in 15-minute steps. When the helper is unavailable or its value is invalid, Start leaves the relay off and the dashboard prompts the operator to set a maximum runtime. |
| Session deadline during steady charging | Every mode requests shutoff at the original deadline, even if the dashboard runtime changes, telemetry stays valid, and draw remains high. |
| Short telemetry gap or invalid sample             | A gap reaching the dwell reset interval while below the stale cutoff, or an invalid sample, resets pending dwell. Fresh qualifying readings start a new dwell if the session can continue.                                                                                                                                                      |
| Identical power readings with fresh reports       | Identical wattage with advancing measurement timestamps keeps telemetry fresh and counts toward any applicable dwell. A cached or older timestamp leaves the last accepted timestamp unchanged.                                                                                                                                                 |
| Steady power with advancing energy readings | A fresh 107 W startup reading and ongoing changes to cumulative energy keep the session active below a 112 W cutoff, even if no new wattage arrives. With 112 W and ongoing energy changes, the cutoff can complete its dwell. If both sources go silent under steady draw, shut off at the stale cutoff. |
| Stale power telemetry with no subsequent report   | At the power stale cutoff, the session faults and requests shutoff. A report at or after the cutoff does not resume it.                                                                                                                                                                                                                         |
| Quiet meter after the charger finishes | With a 300 s stale cutoff, a 0.7 W reading 301 s old and no energy change for 344 s end the session as **Charge complete (power estimate)** and send **Charging finished**. With the default 120 s cutoff, a 0.7 W reading 120 s old and energy still for 163 s also complete. A last reading of 110 W, no energy sensor, an energy change 60 s ago, a completion time longer than the stale cutoff, no established draw, or an unavailable power sensor each end it as **Power telemetry stale**. |
| Shutoff confirmed around the alert | A run that retries shutoff and sees the relay report `off` before notifying skips **Shutoff unconfirmed**. If the alert went out and the relay reports `off` later, the Home Assistant alert is dismissed and the session ends normally. |
| Logbook entry | A stop during charging writes "ended a session: <reason>. Last power reading <W> W, <age> s old." under the automation. A plug turned off while idle writes "switched the plug off: <reason>." A confirmed `off` or a check that changes nothing writes nothing. |
| Battery signal goes stale during a BMS-based 80% session | With fresh power readings and the target unmet, the battery stale cutoff triggers **Battery telemetry stale** and requests shutoff, even if a wattage cutoff is configured. Charging can start again only after confirmed `off` and a new manual request. |
| Automation reload during charging                 | The active session keeps its mode and deadlines. Recovery applies overdue stop rules immediately and resets pending dwell if the session continues.                                                                                                                                                                                             |
| Home Assistant Core restart during charging       | The interrupted session ends. Shutoff is checked, and starting again requires a fresh manual request after `off` is confirmed.                                                                                                                                                                                                                  |
| Relay confirmation or power recovery              | Test `unknown` and `unavailable` before start, during charging, and during shutoff. Starts require confirmed `off`. Loss of relay status during charging ends the session as a fault. Unconfirmed shutoff alerts the user and blocks starts. On reconnect, retry shutoff if the relay reports `on`. Power restoration does not trigger a start. |
| Phone notification | With a mobile notification action and all three events selected, an unconfirmed shutoff, a scheduled start, and a completed session each create a Home Assistant notification titled with the automation's name and run the action with the same title and message. Clearing **Scheduled charging started** keeps the Home Assistant notification but skips the action. A failing action leaves the relay command, session state, and dashboard update in place. |
| Two charger automations | Each automation's notifications use IDs based on its own entity ID, so one charger's notification never replaces the other's. |
| Helper input defaults | Creating an automation after creating the helpers from the table fills in all twelve helper inputs, and changing **Stop when power is** or **For** on the dashboard changes the wattage rule. Without the two optional helpers, the defaults still apply and the rule uses **At or above** and the built-in duration. With the session or runtime helper missing, **Start charging** leaves the relay off. |
| Start and Stop sources | A Start press from the dashboard starts a session. A Start press from another automation leaves the relay off and the session unchanged. A Stop press from another automation ends an active, paused, or scheduled session. Reloading the button helpers or restarting does not count as a press. |
| Relay turned on from Home Assistant | With no session, turning the plug on from the Home Assistant UI switches it back off. A press of the plug's own button starts a session. |
| Session-end notices | A charge that completes sends **Charging finished**, including one detected through a quiet meter. A restart during a scheduled start, stale power telemetry during charging, and peak start during a full off-peak session each send **Charging stopped** with the reason. Stop, a plug shutoff, and a pause for peak pricing send none. |
| Completed or cancelled session                    | A later sensor update or tariff boundary leaves the plug off.                                                                                                                                                                                                                                                                                   |
| Dashboard power and relay history | The chart plots recorded watts against time for 6 hours. When an observed OFF follows an ON, show the OFF time, the session duration, and the last eligible wattage saved before shutoff. A 0 W report after the relay turns off leaves the saved OFF wattage unchanged. |
| Dashboard on a phone | At 360 px wide, the status, Start/Stop button, toggles, warning, tariff bar, last session, and chart fit on one screen without the tariff bar or its legend wrapping, and **noon** is centered under the bar. At 320 px wide, the 48-block bar still fits on one line. The gear opens Settings, whose labels are not cut off, and the back arrow returns to the main view. The gray supervision reminder shows one line while idle and the longer text while a session is scheduled or active. |
| Brief relay toggle | After a 4-minute 7 Wh session, a 2-second toggle at the plug leaves **Last session** showing the 4-minute session. A 4-minute session that used 0 Wh is skipped the same way. A toggle while the relay is on still shows **Started … so far**. |
| Last charge energy use | With 8.082 kWh saved at ON, a reading of 8.190 kWh shows **108 Wh so far** while the relay is on. An energy report after shutoff updates the value. A counter reset below the ON reading shows **No reading recorded**. |
| Editable tariff and 80% cutoff | The dashboard's time controls immediately update the one-row schedule. The default is peak from 16:00 through 20:59:59. Missing or equal times affect starts only when Off-Peak is on. The wattage control updates the 80% rule when no BMS is configured. At 0 W, the wattage-based rule is disabled, and Settings hides the condition and duration and shows **Disabled**. |
| Peak window crossing midnight | With Friday as an eligible day and hours set to 22:00–02:00, show peak on Friday at 22:00 and Saturday at 01:59:59. At 02:00 the window is off-peak unless another eligible window applies. |

## Best-practice references

### E-bike charging

- Approved chargers, supervised charging, and unplugging when charging is
  complete. [CPSC micromobility safety guidance](https://www.cpsc.gov/Safety-Education/Safety-Education-Centers/Micromobility-Information-Center)
- Temperature precautions and signs of battery damage or overheating.
  [U.S. Fire Administration battery fire safety](https://www.usfa.fema.gov/prevention/home-fires/prevent-fires/batteries/)

### Home Assistant automations

- How triggers and conditions behave on startup, reload, and restart.
  [How automations react to changes](https://www.home-assistant.io/docs/automation/how-automations-react-to-changes/)
- Threshold crossings and how reloads affect `for` durations.
  [Numeric-state triggers](https://www.home-assistant.io/triggers/numeric_state/)
- How entity timestamps distinguish state changes, attribute changes, and
  repeated reports. [State and state object](https://www.home-assistant.io/docs/configuration/state_object/)
- Adjustable tariff times and storing an absolute session deadline.
  [Date and time helpers](https://www.home-assistant.io/integrations/input_datetime/)
- Handling overlapping starts and stops.
  [Automation modes](https://www.home-assistant.io/docs/automation/modes/)
- Simulating triggers, inspecting traces, and diagnosing missed runs.
  [Testing automations](https://www.home-assistant.io/docs/automation/testing/) · [Troubleshooting automations](https://www.home-assistant.io/docs/automation/troubleshooting/)
- Plotting recorded power readings in a dashboard.
  [History graph card](https://www.home-assistant.io/dashboards/history-graph/)
