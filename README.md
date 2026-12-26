# idleddc

Dim an external monitor when you step away from a Wayland desktop. Leave a
benchmark, a build or a dashboard visible and bring the brightness back with
your next input. Written in Rust for Linux.

idleddc changes the monitor's hardware brightness over DDC/CI. It creates no
windows, captures no frames and never takes keyboard or pointer focus. It
doesn't change the display mode, keep the computer awake or lock the session.
Your desktop's screen blanking, suspend and security settings still apply.

## Install

idleddc is an independent project for the COSMIC™ desktop and other compatible
Wayland compositors. The Arch package is named **cosmic-ext-idleddc**. The
command is always `idleddc`.

### Arch Linux and CachyOS (x86-64)

Check [AUR availability](https://aur.archlinux.org/packages?K=cosmic-ext-idleddc)
before searching for `cosmic-ext-idleddc` in Shelly with AUR enabled. Once the
package is listed, Shelly can build it and offer updates when the AUR recipe
changes. Review the build files before installing.

You can also install the x86-64 package directly from
[GitHub Releases](https://github.com/kiroushi/idleddc/releases/latest).
Download the `.pkg.tar.zst` and `SHA256SUMS` from the same release into an
empty directory. Check the package hash before installing it.

```sh
sha256sum --check --ignore-missing SHA256SUMS
sudo pacman -U ./cosmic-ext-idleddc-*-x86_64.pkg.tar.zst
```

A direct download adds no update repository. Until the AUR package is
available, repeat these steps to update. The package includes a systemd user
unit. Installation leaves it disabled and grants no hardware permissions.
Continue with [monitor selection](#connect-a-monitor).

If you previously installed from source, stop the old service first. Move
the old `~/.config/systemd/user/idleddc@.service` and `~/.local/bin/idleddc`
out of the way if they are still present. Preserve custom settings as systemd
drop-ins. Reload the user manager and enable the packaged service as below.

### Build from source

Use a recent stable Rust toolchain. The compositor must support
[ext-idle-notify v2](https://wayland.app/protocols/ext-idle-notify-v1).
The daemon listens to input activity on the first Wayland seat, even when a
video player or benchmark inhibits idle. It receives idle and resume events,
without reading individual keystrokes.

```sh
git clone https://github.com/kiroushi/idleddc.git
cd idleddc
cargo build --release --locked
install -Dm755 target/release/idleddc ~/.local/bin/idleddc
install -Dm644 packaging/idleddc@.service ~/.config/systemd/user/idleddc@.service
export PATH="$HOME/.local/bin:$PATH"
idleddc run --dry-run --steps 5:40,10:20,15:5
```

Leave the keyboard and pointer alone for 15 seconds, then move the pointer.
Use Ctrl+C to exit. Dry runs skip all I2C access.

## Connect a monitor

1. Enable DDC/CI in the monitor menu. The display must support reading and
   writing brightness (VCP code `0x10`) in the current picture mode.
2. Load the Linux I2C device interface if needed with `sudo modprobe i2c-dev`.
3. Run `idleddc list` to list adapter names without sending bus
   traffic. Identify the **display** bus via `ddcutil detect` if available, or
   check `ls -l /sys/class/drm/card*-*/ddc`. Some NVIDIA drivers lack these
   symlinks. Use only a known display adapter. Never probe arbitrary motherboard
   buses. The examples below use bus **2**. Replace it with yours throughout.

If you already have read/write access to the device, skip to the probe.
Otherwise, on systems with systemd-logind, copy the exact unique adapter name
from `idleddc list` into a local rule. For example, put this line in
`/etc/udev/rules.d/70-idleddc.rules` after replacing the placeholder.

```udev
SUBSYSTEM=="i2c-dev", ATTR{name}=="YOUR EXACT ADAPTER NAME", TAG+="uaccess"
```

This grants the active local session access to **all devices on that bus**.
Check that the name matches only the intended adapter. Avoid running the
daemon as root.

```sh
sudo udevadm control --reload
sudo udevadm trigger --action=change --settle /sys/class/i2c-dev/i2c-2
```

Probe the display. This reads its EDID, matches the base block with a DRM
connector and queries the current and maximum brightness. It leaves brightness
unchanged. No ddcutil installation is required.

```sh
idleddc probe --bus 2
idleddc run --bus 2 --steps 5:90,10:80
```

The second command is a short live test. Move the pointer to restore the
original setting. Stop it with Ctrl+C before starting the service.

## Run at login

For desktops that activate `graphical-session.target` and export
`WAYLAND_DISPLAY` to the user manager, install one instance per monitor.

```sh
systemctl --user daemon-reload
systemctl --user enable --now idleddc@2.service
journalctl --user -u idleddc@2.service -f
```

Alternatively, add `idleddc run --bus 2` to your compositor's
startup commands, using the full path to the executable.

The default steps are `120:40,300:20,600:5`. Each pair gives total idle
seconds and a percentage of the brightness read at the first step. With a
starting value of 80, the monitor goes to 32 after two minutes, 16 after
five and 4 after ten. Values round up to whole monitor units. A new idle
cycle reads the current brightness again.

To customize a service, run `systemctl --user edit idleddc@2.service` and add

```ini
[Service]
Environment="STEPS=60:70,180:30,900:10"
```

Apply with `systemctl --user restart idleddc@2.service`. Timeouts must
increase and percentages must decrease within 1–99.

## Recovery and limitations

- The daemon checks the monitor identity before writes and reads back each
  change. A second daemon for the same bus and user is rejected.
- Input, Ctrl+C, SIGTERM and Wayland disconnect trigger restoration. If you
  change brightness manually while dimmed, restoration still uses the saved
  value. Avoid running another brightness controller on the same display.
- Restoration can fail after unplugging a monitor, losing permissions, a
  power loss or SIGKILL. Use the monitor's buttons to recover. Recheck the
  bus number after hardware or driver changes. Restart the service after
  replacing a monitor.
- Dimming can reduce light output from static content. It does not guarantee
  protection against OLED burn-in. Keep the monitor's own protections enabled.

To stop automatic dimming, use
`systemctl --user disable --now idleddc@2.service`. After upgrading, restart each active instance
with `systemctl --user restart idleddc@2.service` or log in again.
To uninstall, use your package manager or remove the locally installed user
unit and executable. Reload the user manager and remove any dedicated udev
rule you added. Reload udev and retrigger the adapter.

## Distribution builds

The [System76 project template](https://github.com/pop-os/cosmic-app-template)
describes the `just` recipes. Use `just` for a normal release build. To build
offline, run `just vendor` during source preparation, include `vendor.tar` in
the build tree, then run `just build-vendored`. Stage files for a distribution
with `just rootdir="$pkgdir" prefix=/usr install`. This installs the systemd user
unit, command, license, documentation and AppStream metadata.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
# Optional, leave the Wayland seat idle for five seconds
cargo test --locked --test cli -- --ignored
```

See [Releasing](RELEASING.md) for the GitHub and AUR publishing steps.

[MIT license](LICENSE)
