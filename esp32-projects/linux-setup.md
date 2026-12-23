# Linux development setup

This installs [ESP-IDF](https://docs.espressif.com/projects/esp-idf/en/stable/esp32c6/get-started/linux-setup.html),
Espressif's development framework, inside an Ubuntu 24.04
[Distrobox](https://distrobox.it/) container. Commands are marked **host** or
**container**.

For the Rust projects, do steps 1 and 2 here, then continue with
[Rust and VS Code setup](rust-setup.md).

## Why Distrobox

The compiler, Python packages and other tools stay out of your host system, and
you can delete them all by removing the container. Your files and USB devices
remain available inside it, so flashing works without extra configuration.

Distrobox is **not a security sandbox**. The container can read and write your
real home folder and access host devices. It keeps dependencies separate; it
doesn't protect you from untrusted code.

## 1. Allow access to the serial port (host)

Install Distrobox and Podman from your distribution's packages. Then add
yourself to the group that owns serial ports. On Fedora, Debian and Ubuntu:

```bash
sudo usermod -a -G dialout $USER
```

On Arch, use `uucp` instead of `dialout`.

**Log out and back in**, then check that the group is listed:

```bash
id -nG
```

## 2. Create the container (host)

```bash
distrobox create --name esp32 --image docker.io/library/ubuntu:24.04 --home "$HOME/distrobox/esp32" --additional-packages "git curl ca-certificates build-essential"
```

`--home` gives the container its own home folder, so ESP-IDF doesn't add files
to yours.

Go to this `esp32-projects` folder and enter the container. The first start
takes longer while it installs packages.

```bash
distrobox enter --clean-path esp32
```

`--clean-path` stops the container inheriting your host's `PATH`, which could
make it run tools from your host instead of its own.

## 3. Install ESP-IDF (container)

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
`eim install --target esp32c6 -i v6.1.1`. That was
the stable release when this guide was written (December 2026).

## 4. Build and flash a test project (container)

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

| Problem | Try |
| --- | --- |
| No `/dev/ttyUSB*` or `/dev/ttyACM*` | Use another cable, as some only carry power. On the host, run `sudo dmesg` after plugging in the board. |
| `Permission denied` on the port | Check that `id -nG` on the host lists `dialout`. If you were added after the container started, log in again, run `distrobox stop esp32` and re-enter. |
| Flashing can't connect | Hold `BOOT`, press and release `RESET`, release `BOOT`, then flash again. |
| Port is busy | Close any other serial monitor using it. |
| `idf.py: command not found` | Run `eim shell` in the container. |

## Remove everything (host)

```bash
distrobox rm esp32
```

This leaves the container's home folder, `~/distrobox/esp32`, in place. Delete
that folder too to remove ESP-IDF, after checking it holds nothing you want to
keep.

## References

- [ESP-IDF: serial connection](https://docs.espressif.com/projects/esp-idf/en/stable/esp32c6/get-started/establish-serial-connection.html)
- [ESP-IDF: start a project](https://docs.espressif.com/projects/esp-idf/en/stable/esp32c6/get-started/linux-macos-start-project.html)
- [EIM commands](https://docs.espressif.com/projects/idf-im-ui/en/latest/cli_commands.html) and [EIM FAQ](https://docs.espressif.com/projects/idf-im-ui/en/latest/faq.html), the source of the signed repository steps
- [distrobox create](https://distrobox.it/usage/distrobox-create/)
