# pa001-led-matter

The board's RGB LED as a color light in Home Assistant, over
[Matter](https://www.home-assistant.io/integrations/matter/). There are two
firmwares with the same features:

| Firmware | Network | Product ID |
| --- | --- | --- |
| `wifi` | Wi-Fi | `0x8001` |
| `thread` | Thread, through a border router | `0x8002` |

> [!NOTE]
> **Work in progress.** The Thread firmware builds, but hasn't run on a board.

## Use

Home Assistant controls the power, brightness, color and white temperature. SW1,
the `BOOT` button, works without a network too, and Home Assistant follows it:

| SW1 | Effect |
| --- | --- |
| Press | On or off |
| Press twice | Next color: red, green, blue, white. Also switches the light on |
| Hold 5 seconds, until the LED pulses cyan | Opens pairing for 3 minutes, to add another controller |
| Hold 10 seconds, until the LED blinks red fast | Factory reset when you let go: forgets the pairing, network and light state |

Letting go between 0.8 and 5 seconds does nothing. The LED also pulses cyan while
pairing is open, and blinks when Home Assistant identifies the device.

With the Thread firmware, opening pairing with SW1 takes the light off the network
until pairing closes, because the radio switches to Bluetooth. Sharing the light
from Home Assistant instead keeps it connected.

The light comes back as it was after a power cut. The LED is limited to a quarter
of its power, because it is uncomfortable to look at above that.

## Build and flash

Set up the tools with [Rust and VS Code setup](../../docs/rust-setup.md), connect
the board's `USB` port, and run these in the container from this folder.

Erase the board if it last ran another project, or the other firmware. Other
projects keep their program where this one keeps its pairing.

```bash
espflash erase-flash
```

Then flash one of the firmwares:

```bash
just flash wifi
```

```bash
just flash thread
```

Flashing the same firmware again keeps the pairing. Before switching to the other
one, also remove the light from Home Assistant.

`just check` runs the same checks as GitHub, and `just` lists every command.

## Pair with Home Assistant

The firmwares use the Matter project's test identity, which Home Assistant and
Android reject at first. Set these up once:

1. On Android, add vendor ID `0xFFF1` with product IDs `0x8001` and `0x8002` to a
   project in the Google Home Developer Console. The phone does the pairing, and
   it [only accepts registered test devices](https://developers.home.google.com/matter/integration/pair).
2. In Home Assistant, open the Matter Server's configuration, turn on
   `enable_test_net_dcl` and restart it.

> [!NOTE]
> With `enable_test_net_dcl` on, Home Assistant accepts any test device that you
> choose to add, not only this one.

Then pair the board within 15 minutes of starting it:

1. For the Wi-Fi firmware, connect the phone to a **2.4 GHz** network. The phone
   gives the board the network that it is using, and the board can't use 5 or
   6 GHz.
2. In the Home Assistant app, add a Matter device with the code `3497-011-2332`.

Both firmwares have the same code, so pair one board at a time. A board that
isn't paired also shows a QR code in its log when it starts, which is different
for each firmware.

With the Wi-Fi firmware, the router lists the board as `esp32-` and the last six
digits of its MAC address, such as `esp32-A1B2C3`.

After a restart, Home Assistant reconnects within a few seconds. After a longer
power cut it can take about two minutes.

## Diagnostics

Home Assistant's **Download diagnostics**, on the device's page, always includes
the firmware version, running time, number of restarts, reason for the last one
and network details, such as the Wi-Fi signal.

To find out more, flash the firmware with diagnostics. It works the same
otherwise, and keeps the pairing:

```bash
just flash-diag wifi
```

```bash
just flash-diag thread
```

This adds:

- **The chip's temperature** as a sensor in Home Assistant. It is measured every
  30 seconds and sent when it changes by 0.5 °C. The chip is warmer than the room.
  Below -10 °C and above 80 °C, it shows no value.
- **Memory use** in the downloaded diagnostics.
- **The board's health** in the log, once a minute, with the Wi-Fi signal or the
  role in the Thread network.
- `+diag` at the end of the firmware version.

Except for the temperature, Home Assistant only gets these values when the board
connects. The log has the current ones:

```text
Health: up 120 s, boot Unspecified, 24 reboots, 43.1 C, heap 52440 used 49960 free 56072 peak, stack 151412 of 177944 never used, 4 saves, 0 LED errors
Wi-Fi signal: -44 dBm
```

Memory is in bytes. `peak` is the most heap used since the start, and `saves` is
how many values were saved to flash since then. A heap use that keeps growing,
or a restart that nobody asked for, points to a problem. `boot Unspecified` is
normal after flashing or opening the log, because the USB port restarts the
board.

## Troubleshooting

| Problem | Try |
| --- | --- |
| The firmware crashes when it starts, or forgets its pairing | Data from another project may be in the way. [Erase the board](#build-and-flash), flash it and pair it again. |

## What's here

| Path | Contents |
| --- | --- |
| `crates/pa001-core` | What SW1 and the LED do, without any hardware or Matter code |
| `crates/pa001-matter` | The Matter light, its test identity, its storage and the board's LED and SW1, shared by both firmwares |
| `crates/pa001-led-matter-over-wifi` | The Wi-Fi firmware |
| `crates/pa001-led-matter-over-thread` | The Thread firmware |
| `partitions.csv` | How the 8 MB of flash is divided |

The firmwares are always built one at a time. Building them together would turn
on both radios in each.

## Dependencies

`rs-matter-embassy`, which runs Matter on the chip, has no usable release yet.
It and the versions of `rs-matter`, `openthread` and `embassy` that it needs come
from GitHub, pinned to exact commits in [Cargo.toml](Cargo.toml). Change them
together.

Both firmwares use Rust cryptography. That way OpenThread's ready-made library
works, and no C compiler is needed.
