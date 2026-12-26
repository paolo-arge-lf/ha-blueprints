# Container setup

Every project here is built inside an Ubuntu 24.04
[Distrobox](https://distrobox.it/) container on Linux. Do this once, then
continue with the tools you need:

- [Rust and VS Code setup](rust-setup.md), for the projects in this repository
- [ESP-IDF setup](esp-idf-setup.md), for projects written in C

Commands are marked **host** or **container**.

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

The container is defined in [env/distrobox.ini](../env/distrobox.ini). Create it
from the `esp32-projects` folder:

```bash
distrobox assemble create --file env/distrobox.ini
```

It has its own home folder, `~/distrobox/esp32`, so the tools don't add files to
yours.

Enter the container from the same folder. The first start takes longer while it
installs packages.

```bash
distrobox enter --clean-path esp32
```

`--clean-path` stops the container inheriting your host's `PATH`, which could
make it run tools from your host instead of its own.

## Troubleshooting

| Problem | Try |
| --- | --- |
| No `/dev/ttyUSB*` or `/dev/ttyACM*` | Use another cable, as some only carry power. On the host, run `sudo dmesg` after plugging in the board. |
| `Permission denied` on the port | Check that `id -nG` on the host lists `dialout`. If it doesn't, log out of the desktop and back in, or restart the computer. Then run `distrobox stop esp32`, which also closes the container's VS Code, and start again. |
| Flashing can't connect | Hold `BOOT`, press and release `RESET`, release `BOOT`, then flash again. |
| Port is busy | Close any other serial monitor using it. |
| ``linker `cc` not found``, or `command not found` for `just` or `gpg` | Your container is older than these tools. In it, run `sudo apt install build-essential just gnupg`. |

## Change the container (host)

After `env/distrobox.ini` changes, create the container again, from
`esp32-projects`:

```bash
distrobox assemble create --replace --file env/distrobox.ini
```

This deletes the container first. What is in its home folder stays, such as Rust
and your VS Code settings. Anything you installed with `apt` is lost, such as
[VS Code](rust-setup.md#3-install-vs-code-container) itself, so install that
again.

## Remove everything (host)

```bash
distrobox rm esp32
```

This leaves the container's home folder, `~/distrobox/esp32`, in place. Delete
that folder too to remove the installed tools, after checking it holds nothing
you want to keep.

## References

- [Serial connection to the ESP32-C6](https://docs.espressif.com/projects/esp-idf/en/stable/esp32c6/get-started/establish-serial-connection.html)
- [distrobox assemble](https://distrobox.it/usage/distrobox-assemble/)
