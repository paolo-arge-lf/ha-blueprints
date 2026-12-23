# pa001-led-matter

The board's RGB LED as a color light in Home Assistant, over
[Matter](https://www.home-assistant.io/integrations/matter/). There are two
firmwares with the same features:

| Firmware | Network | Product ID |
| --- | --- | --- |
| `wifi` | Wi-Fi | `0x8001` |
| `thread` | Thread, through a border router | `0x8002` |

> [!NOTE]
> **Work in progress.** Both firmwares build and describe the full light, but
> they only log changes. They don't control the LED or read SW1 yet, so the LED
> keeps the last color it was given until the board loses power. The Wi-Fi
> firmware works with Home Assistant. The Thread firmware hasn't run on a board.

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

After a restart, Home Assistant can take about two minutes to reconnect.

## Troubleshooting

| Problem | Try |
| --- | --- |
| The firmware crashes when it starts, or forgets its pairing | Data from another project may be in the way. [Erase the board](#build-and-flash), flash it and pair it again. |

## What's here

| Path | Contents |
| --- | --- |
| `crates/pa001-core` | What SW1 and the LED do, tested on the computer. The firmwares don't use it yet |
| `crates/pa001-matter` | The light, its test identity and its storage, shared by both firmwares |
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
