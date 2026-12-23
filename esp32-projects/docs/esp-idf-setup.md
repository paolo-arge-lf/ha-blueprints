# ESP-IDF setup

This installs [ESP-IDF](https://docs.espressif.com/projects/esp-idf/en/stable/esp32c6/get-started/linux-setup.html),
Espressif's C development framework, in the `esp32` container. The Rust projects
here don't need it.

**First do [Container setup](container-setup.md).** Run everything below in the
container.

## 1. Install ESP-IDF

ESP-IDF is installed with Espressif's installation manager, EIM. Add its signed
package repository:

```bash
sudo install -m 0755 -d /etc/apt/keyrings
```

```bash
sudo curl -fsSL https://dl.espressif.com/dl/eim/eim.gpg -o /etc/apt/keyrings/eim.gpg
```

```bash
sudo chmod 0644 /etc/apt/keyrings/eim.gpg
```

```bash
sudo curl -fsSL https://dl.espressif.com/dl/eim/eim.sources -o /etc/apt/sources.list.d/espressif.sources
```

Install EIM, then the latest stable ESP-IDF with only the ESP32-C6 tools. Allow
about 8 GB of disk space.

```bash
sudo apt update && sudo apt install eim-cli
```

```bash
eim install --target esp32c6
```

To install a particular version instead, use
`eim install --target esp32c6 -i v6.1.1`. That was the stable release when this
guide was written (December 2026).

## 2. Build and flash a test project

Open a shell with the ESP-IDF tools available. Do this each time you enter the
container:

```bash
eim shell
```

If it says no version is selected, run `eim select` first.

Copy the example and build it. ESP-IDF doesn't support spaces in project paths.

```bash
cp -r "$IDF_PATH/examples/get-started/hello_world" .
```

```bash
cd hello_world
```

```bash
idf.py set-target esp32c6
```

```bash
idf.py build
```

Connect either USB-C port with a cable that carries data, then find its device
name. The `UART` port appears as `ttyUSB*` and the `USB` port as `ttyACM*`; an
error about the other name is normal.

```bash
ls /dev/ttyUSB* /dev/ttyACM*
```

Flash it and open the serial monitor. This replaces the program on the board.
Use your own port name, for example `/dev/ttyACM0` for the `USB` port:

```bash
idf.py -p /dev/ttyUSB0 flash monitor
```

You should see `Hello world!`, then a 10-second countdown before the board
restarts and repeats. Press `Ctrl+]` to leave the monitor.

### Check the flash size

```bash
python -m esptool --port /dev/ttyUSB0 flash-id
```

If it reports 8 MB, you can set that size under **Serial flasher config** in
`idf.py menuconfig`.

## Debugging over JTAG (optional)

The `USB` port has a built-in JTAG debugger. It needs Espressif's OpenOCD udev
rules, installed on the **host** because the host manages the devices. See
[Configure the built-in JTAG interface](https://docs.espressif.com/projects/esp-idf/en/stable/esp32c6/api-guides/jtag-debugging/configure-builtin-jtag.html).

## Troubleshooting

For ports, permissions and flashing, see
[Container setup](container-setup.md#troubleshooting). If you get
`idf.py: command not found`, run `eim shell`.

## References

- [ESP-IDF: start a project](https://docs.espressif.com/projects/esp-idf/en/stable/esp32c6/get-started/linux-macos-start-project.html)
- [EIM commands](https://docs.espressif.com/projects/idf-im-ui/en/latest/cli_commands.html) and [EIM FAQ](https://docs.espressif.com/projects/idf-im-ui/en/latest/faq.html), the source of the signed repository steps
