# Home Assistant blueprints and ESP32 projects

By Paolo Argentieri ([paolo-arge-lf](https://github.com/paolo-arge-lf)):

- [Blueprints](#blueprints) to import into Home Assistant
- [ESP32 projects](#esp32-projects): firmware in Rust for ESP32 boards, with
  guides to set up the tools

## Blueprints

Each blueprint has its own folder with a setup guide.

| Blueprint | What it does | Import |
| --- | --- | --- |
| [Supervised off-peak e-bike charger](ebike-charger/) | Charges an e-bike through a power-monitoring smart plug, shifts charging to off-peak hours, can stop at an estimated 80%, and confirms the plug switched off. Includes a phone-friendly dashboard. | [![Import blueprint](https://my.home-assistant.io/badges/blueprint_import.svg)](https://my.home-assistant.io/redirect/blueprint_import/?blueprint_url=https%3A%2F%2Fgithub.com%2Fpaolo-arge-lf%2Fha-blueprints%2Fblob%2Fmain%2Febike-charger%2Febike-charger.yaml) |

To import by hand, go to **Settings → Automations & scenes → Blueprints →
Import blueprint** and paste the blueprint file's GitHub URL.

## ESP32 projects

| Project | What it does | Board |
| --- | --- | --- |
| [esp32-rgb](esp32-projects/projects/esp32-rgb/) | Fades the built-in RGB LED around the color wheel. A button switches between fast and slow. | [ESP32-C6-DevKitC-1](esp32-projects/docs/boards/esp32-c6-devkitc-1.md) |
| [pa001-led-matter](esp32-projects/projects/pa001-led-matter/) | Makes the built-in RGB LED a Matter light for Home Assistant, over Wi-Fi or Thread. | [ESP32-C6-DevKitC-1](esp32-projects/docs/boards/esp32-c6-devkitc-1.md) |

To build one, start with the [ESP32 projects guide](esp32-projects/). The tools
run in a container on Linux.

## Problems and changes

Report problems in [Issues](https://github.com/paolo-arge-lf/ha-blueprints/issues),
and security problems privately, as [SECURITY.md](SECURITY.md) explains. To
change something, see [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE)
