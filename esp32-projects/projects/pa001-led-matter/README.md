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
> they only log changes. They don't control the LED or read SW1 yet. The Wi-Fi
> firmware starts on the board, but pairing hasn't been tested. The Thread
> firmware hasn't run on a board.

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

## What's here

| Path | Contents |
| --- | --- |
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
