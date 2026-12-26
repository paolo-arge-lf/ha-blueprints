# ESP32 projects

| Project | What it does | Board | Built with |
| --- | --- | --- | --- |
| [esp32-rgb](projects/esp32-rgb/) | Fades the built-in RGB LED around the color wheel. SW1 switches between fast and slow. | [ESP32-C6-DevKitC-1](docs/boards/esp32-c6-devkitc-1.md) | Rust, esp-hal |
| [pa001-led-matter](projects/pa001-led-matter/) | The built-in RGB LED as a Matter light for Home Assistant, over Wi-Fi or Thread. | [ESP32-C6-DevKitC-1](docs/boards/esp32-c6-devkitc-1.md) | Rust, esp-hal, rs-matter |

## Get started

1. [Container setup](docs/container-setup.md): serial port access and the Distrobox container
2. [Rust and VS Code setup](docs/rust-setup.md): tools, daily use and adding projects

[ESP-IDF setup](docs/esp-idf-setup.md) is only for projects written in C.

The [board guide](docs/boards/esp32-c6-devkitc-1.md) covers the ports, pins to be
careful with, and Espressif's schematics and datasheets.

## What's here

| Folder | Contents |
| --- | --- |
| `projects` | One folder per project, each independent of the others |
| `docs` | Setup and board guides |
| `env` | The definition of the container that projects are built in |
| `scripts` | The script behind `just new`, which creates a project |

In the container, run `just` to list the shared commands.

## Software documentation

- [ESP-IDF programming guide for ESP32-C6](https://docs.espressif.com/projects/esp-idf/en/stable/esp32c6/get-started/index.html)
- [esptool](https://docs.espressif.com/projects/esptool/en/latest/esp32c6/)
- [Rust on Espressif](https://docs.espressif.com/projects/rust/), with the book and the esp-hal reference
- [ESPHome ESP32 platform](https://esphome.io/components/esp32/), for Home Assistant devices. It supports the ESP32-C6 through the ESP-IDF framework.
