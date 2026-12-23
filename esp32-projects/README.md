# ESP32 projects

Projects based on an ESP32-C6-DevKitC-1 style board.

| Project | What it does | Language |
| --- | --- | --- |
| [esp32-rgb](esp32-rgb/) | Fades the built-in RGB LED around the color wheel. SW1 switches between fast and slow. | Rust |

Set up your computer:

1. [Linux development setup](linux-setup.md): serial port access, the Distrobox container, and ESP-IDF for C projects
2. [Rust and VS Code setup](rust-setup.md): for the Rust projects. It needs only the first two steps of the Linux guide.

## The board

<img src="images/esp32-c6-devkitc-1.jpg" alt="Top view of the ESP32-C6 board: ESP32-C6-WROOM-1 module at the top, RESET and BOOT buttons, and two USB-C ports labelled UART and USB at the bottom" width="300">

| Part | Details |
| --- | --- |
| Module | ESP32-C6-WROOM-1 with PCB antenna, marked `MCN8`. The board in the photo has 8 MB of flash; check yours [with Rust](rust-setup.md#check-the-board-container) or [with ESP-IDF](linux-setup.md#check-the-flash-size). |
| Chip revision | v0.2. Some v0.2 chips have a system timer fault; see [ESPHome's ESP32-C6 notes](https://esphome.io/components/esp32/#esp32-c6). |
| `UART` USB-C port | Goes through the CP2102 USB-to-serial chip. Appears on Linux as `/dev/ttyUSB*`. |
| `USB` USB-C port | Goes straight to the ESP32-C6, for flashing, console and JTAG debugging. Appears on Linux as `/dev/ttyACM*`. |
| RGB LED | Addressable (WS2812 type), on GPIO8 |
| Buttons | `RESET` (SW2) restarts the board. `BOOT` (SW1) is on GPIO9, and programs can use it as a normal button. Hold `BOOT` and press `RESET` to enter download mode. |

The header labels match Espressif's pinout. The photo alone doesn't show who
made the board, so treat Espressif's schematics as a reference: a compatible
board may use different components.

### Before wiring anything

- **Use one power source at a time:** USB, the `5V` and `G` pins, or the `3V3`
  and `G` pins.
- **Take care with GPIO4, 5, 8, 9 and 15.** These are strapping pins, read at
  reset, so external circuits on them can change how the board boots.
- **Leave GPIO12 and GPIO13 free** if you use the `USB` port. They are its data
  lines.
- **GPIO16 (`TX`) and GPIO17 (`RX`)** are the serial port behind the `UART`
  connector.

## Official documentation

Board:

- [ESP32-C6-DevKitC-1 user guide](https://documentation.espressif.com/esp-dev-kits/en/latest/esp32c6/esp32-c6-devkitc-1/user_guide.html), with the full pinout
- Schematics, by the PW number of an Espressif board:
  - [v1.4](https://dl.espressif.com/dl/schematics/esp32-c6-devkitc-1-schematics_v1.4.pdf): PW-2024-03-0595, PW-2024-03-0921 and later
  - [v1.3](https://dl.espressif.com/dl/schematics/esp32-c6-devkitc-1-schematics_v1.3.pdf): PW-2023-07-0440 and later
  - [v1.2](https://dl.espressif.com/dl/schematics/esp32-c6-devkitc-1-schematics_v1.2.pdf): before PW-2023-07-0440
- [PCB layout](https://dl.espressif.com/dl/schematics/esp32-c6-devkitc-1-pcb-layout_v1.2.pdf) and [dimensions](https://dl.espressif.com/dl/schematics/esp32-c6-devkitc-1-dimensions_v1.2.pdf)

Chip and module:

- [ESP32-C6 datasheet](https://documentation.espressif.com/esp32-c6_datasheet_en.pdf)
- [ESP32-C6-WROOM-1 datasheet](https://documentation.espressif.com/esp32-c6-wroom-1_wroom-1u_datasheet_en.pdf)
- [ESP32-C6 technical reference manual](https://documentation.espressif.com/esp32-c6_technical_reference_manual_en.pdf)

Software:

- [ESP-IDF programming guide for ESP32-C6](https://docs.espressif.com/projects/esp-idf/en/stable/esp32c6/get-started/index.html)
- [esptool](https://docs.espressif.com/projects/esptool/en/latest/esp32c6/)
- [Rust on Espressif](https://docs.espressif.com/projects/rust/), with the book and the esp-hal reference
- [ESPHome ESP32 platform](https://esphome.io/components/esp32/), for Home Assistant devices. It supports the ESP32-C6 through the ESP-IDF framework.
