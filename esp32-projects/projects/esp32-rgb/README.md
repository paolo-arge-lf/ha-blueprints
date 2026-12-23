# esp32-rgb

Moves the board's RGB LED smoothly around the color wheel: red, yellow, green,
cyan, blue, magenta and back to red.

Press **SW1** (the `BOOT` button) to switch speed. The color carries on from
where it is.

| Speed | One full turn |
| --- | --- |
| Fast (at power-up) | 5 seconds |
| Slow | 2 minutes |

It runs from any USB power source; a computer is only needed to flash it.

## Build and flash

Set up the tools with [Rust and VS Code setup](../../docs/rust-setup.md), connect the
board's `USB` port, and run this in the container from this folder:

```bash
cargo run --release
```

The log shows each speed change and how long each turn took. Press `Ctrl+C` to
stop watching; the LED keeps running.

Test the color, speed and button logic without a board:

```bash
cargo test-host
```

## Change it

| Setting | Where |
| --- | --- |
| Turn times | `seconds_per_turn` in [src/cycle.rs](src/cycle.rs) |
| Brightness, 25% by default | `MAX_BRIGHTNESS` in [src/color.rs](src/color.rs) |
| Pins (LED on GPIO8, SW1 on GPIO9) | [src/bin/main.rs](src/bin/main.rs) |

## How it works

- **LED:** the WS2812 needs pulses timed to fractions of a microsecond, so the
  chip's RMT peripheral generates them. The color updates about 250 times a
  second.
- **Smooth slow fades:** the LED has few brightness levels at 25%. Alternating
  quickly between neighbouring levels hides the steps.
- **SW1:** a press must be steady for about 20 ms, so contact bounce doesn't
  count as extra presses.

Holding `BOOT` while pressing `RESET` still enters download mode; the program
only reads SW1 once it is running.
