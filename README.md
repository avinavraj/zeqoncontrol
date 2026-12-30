# zeqoncontrol

A lightweight, hardware-styled audio mixer, Bluetooth codec switcher, VC routing guard, and 10-band equalizer for Linux — built in Rust on top of PipeWire and WirePlumber.

`zeqoncontrol` started as a practical replacement for `pavucontrol` on CachyOS + Hyprland: something fast, visually intentional, and able to fix everyday annoyances like Bluetooth headsets switching into low-quality hands-free mode when joining a voice call, apps jumping to the wrong output, or needing a separate heavy DSP suite just to run an equalizer.

- **Single native binary** (~9 MB release build, GPU-rendered with `eframe`/`egui` over Glow)
- **Zero telemetry, zero `unsafe` Rust, zero root privileges required**
- **Never modifies `/etc` or restarts your main PipeWire daemon**
- **Keeps working after you close the window** via clean, removable systemd user services

---

## Features

### Four focused panels

| Panel | Purpose |
| --- | --- |
| **DECK** | Everyday controls: Master rotary knob, real stereo L/R Balance knob, output/app/mic faders (optional 150% boost with amber clip warnings), **VC Guard** toggles (`BT LOCK`, `PIN OUT`, `PIN MIC`), dynamic **Codec / Profile** dropdown, quick mute/EQ/output/mic/lock buttons, live service status, and a real audio-reactive FFT spectrum meter. |
| **EQ** | Sound shaping: 10 vertical hardware sliders (`32 Hz` → `16 kHz`, Q `1.41`), a taller interactive frequency response curve (drag, scroll wheel, or double-click to reset), **Dynamic Bass Boost** (`85 Hz` low-shelf), **Air / Clarity** (`10 kHz` high-shelf), **Preamp Trim**, **Auto-Headroom** anti-clipping protection, and 8 presets. Saves **per-device EQ profiles** automatically. |
| **PLAYBACK** | Full `pavucontrol` replacement: one-click **Routing Scenes** (e.g., *VC Split*, *Solo*, *Speakers*), outputs and inputs with default selection, persistent device `LOCK`, profile/codec pickers, playback app streams with volume, mute, output routing, persistent `PIN`, and per-app **`EQ` / `RAW`** split bypass — plus a **Recording / Mic Apps** list with per-app mic routing. |
| **SET** | Appearance and system controls: 5 LED themes, glow intensity, corner screws, live FFT meter toggle, optional 150% volume overdrive, PipeWire lock preferences, **system tray icon**, background service controls, and keyboard hotkey legend. |

### Built-in themes
Matte anodized charcoal chassis with 5 switchable LED accents:
- **Phosphor Emerald** (`#1FC76E`) — default
- **Deep Sage / Moss** (`#2FA87C`)
- **Signal Lime** (`#96DB28`)
- **Tungsten Amber** (`#F29325`)
- **Precision Teal** (`#1FB8B8`)

### Background persistence (stays active after closing)
Closing the GUI window does **not** kill your equalizer, Bluetooth lock, codec, or device pins:
- **10-band EQ:** runs as an isolated user service (`zeqoncontrol-dsp.service`) executing `pipewire -c ~/.config/zeqoncontrol/dsp.conf`. Stops cleanly on bypass or uninstall.
- **Output / Mic locks, disconnect fallback & app pins:** enforced by `zeqoncontrol-guard.service` (`zeqoncontrol --daemon`). If a locked Bluetooth headset disconnects, audio and EQ automatically fall back to your connected system output — and snap back when it reconnects.
- **Bluetooth HFP autoswitch lock:** persisted natively through WirePlumber 0.5 (`wpctl settings --save bluetooth.autoswitch-to-headset-profile false`).
- **Selected codec/profile & per-device reconnect memory:** preferred codec and volume are remembered per Bluetooth headset and automatically restored on reconnect.
- **System tray icon (optional):** native StatusNotifierItem icon (via pure-Rust `ksni`) running inside `zeqoncontrol-guard.service` with quick Mute, EQ, BT Lock, Output switcher, and Routing Scenes menu.

### Keyboard hotkeys
| Key | Action |
| --- | --- |
| `1` / `2` / `3` / `4` | Switch tabs (`DECK` / `EQ` / `PLAYBACK` / `SET`) |
| `M` | Toggle master mute |
| `E` | Toggle persistent 10-band EQ service |
| `B` | Toggle Bluetooth HFP lock |
| `↑` / `↓` | Adjust master volume `±5%` |
| `Esc` | Close GUI window (background services keep running) |

### Real audio-reactive spectrum
The meter captures `@DEFAULT_MONITOR@` via `parec` (24 kHz mono) and runs a pure-Rust 512-point Hann-windowed radix-2 FFT across 14 log-spaced bands (`30 Hz` → `11.8 kHz`). Bars respond to actual playback and drop to zero on silence. You can turn it off anytime in **SET** (`LIVE FFT SPECTRUM METER`).

---

## Supported Operating Systems

| OS / Distribution | Status | Install Method |
| --- | --- | --- |
| **CachyOS** | Tested | `./install.sh` or `makepkg -si` |
| **Arch Linux** | Supported | `./install.sh` or `makepkg -si` |
| **EndeavourOS** | Supported | `./install.sh` or `makepkg -si` |
| **Garuda / Manjaro / ArcoLinux** | Supported | `./install.sh` or `makepkg -si` |
| **NixOS** | Flake provided (untested on target) | `nix run .` or flake input |
| **Other Linux distros (PipeWire + WirePlumber)** | Should work from source | `cargo build --release` + `./install.sh` |

> **Requirement:** PipeWire + WirePlumber (0.5+ recommended for persistent `wpctl settings`).

---

## Supported Window Managers & Desktop Environments

`zeqoncontrol` is built with both **Wayland and X11** support (`app_id` / `WM_CLASS`: `zeqoncontrol`) and scrolls cleanly whether floating or tiled.

- **Wayland WMs:** Hyprland, Sway, Niri, River
- **X11 WMs:** i3, bspwm, Qtile, AwesomeWM
- **Full Desktop Environments:** KDE Plasma, GNOME, XFCE, COSMIC, Cinnamon

Ready-to-copy floating window rules, keybinds, and a Waybar module are in [`configs/wm-snippets.md`](configs/wm-snippets.md).

---

## Requirements

Runtime tools & libraries:
- `pipewire` (with `libpipewire-module-filter-chain`, included by default)
- `wireplumber`
- `libpulse` / `pulseaudio-utils` (provides `pactl` for stream routing & L/R balance, and `parec` for the live FFT meter)
- `systemd` (optional, for persistent user services)
- OpenGL / EGL (`libglvnd`), `wayland`, `libxkbcommon`, `libx11`

Build dependencies:
- Rust toolchain (1.95+ recommended) & `cargo`
- `pkg-config`

On Arch / CachyOS / EndeavourOS:
```bash
sudo pacman -S --needed rust pkgconf pipewire wireplumber libpulse libglvnd wayland libxkbcommon libx11
```

---

## Installation

### 1. One-line install (prebuilt binary, no `sudo`)
Downloads the latest GitHub release binary (`x86_64`), desktop entry, icons, and enables `zeqoncontrol-guard.service`:
```bash
curl -fsSL https://raw.githubusercontent.com/avinavraj/zeqoncontrol/main/scripts/install-release.sh | bash
```
*(Pin a specific release with `ZEQON_VERSION=v0.1.0` before `bash`. You can review [`scripts/install-release.sh`](scripts/install-release.sh) before running it.)*

### 2. Build from source (user-local, no `sudo`)
```bash
git clone https://github.com/avinavraj/zeqoncontrol.git
cd zeqoncontrol
cargo build --release
./install.sh
```

`install.sh` installs:
- `~/.local/bin/zeqoncontrol`
- `~/.local/share/applications/zeqoncontrol.desktop`
- `~/.local/share/icons/hicolor/scalable/apps/zeqoncontrol.svg`
- `~/.config/systemd/user/zeqoncontrol-guard.service` (enabled & started)

It also detects your active WM and prints the matching floating rule snippet.

### 3. Arch / CachyOS / EndeavourOS package (`PKGBUILD`)
```bash
makepkg -si
```
*(After building with `makepkg`, update `url` in `PKGBUILD` if you fork or publish to the AUR.)*

### 4. NixOS (`flake.nix`)
```bash
nix run .
```
Or add it as a flake input and include `inputs.zeqoncontrol.packages.${pkgs.system}.default` in `environment.systemPackages`.

### Uninstall
```bash
./uninstall.sh
```
Disables and removes both user systemd services, the binary, desktop entry, and icon. Your config file under `~/.config/zeqoncontrol/` is left untouched so you can back it up or delete it manually.

---

## CLI Usage

| Command | Description |
| --- | --- |
| `zeqoncontrol` | Launch the GUI (Wayland & X11) |
| `zeqoncontrol --daemon` | Run the headless background audio guard daemon |
| `zeqoncontrol --status` | Print PipeWire, active output, EQ service, guard service, BT lock, and pinned device status |
| `zeqoncontrol --waybar` | Output JSON status (`text`, `tooltip`, `class`) for Waybar and similar bars |
| `zeqoncontrol --toggle-eq` | Toggle the persistent 10-band EQ service on/off |
| `zeqoncontrol --toggle-mute` | Toggle mute on the default output device |
| `zeqoncontrol --help` | Show CLI help |

### Quick Hyprland snippet
```ini
windowrulev2 = float, class:^(zeqoncontrol)$
windowrulev2 = size 520 790, class:^(zeqoncontrol)$
windowrulev2 = center, class:^(zeqoncontrol)$

bind = SUPER, A, exec, zeqoncontrol
bind = SUPER SHIFT, M, exec, zeqoncontrol --toggle-mute
bind = SUPER SHIFT, E, exec, zeqoncontrol --toggle-eq
```

### Quick Waybar snippet
```jsonc
"custom/zeqoncontrol": {
    "exec": "zeqoncontrol --waybar",
    "return-type": "json",
    "interval": 2,
    "on-click": "zeqoncontrol",
    "on-click-right": "zeqoncontrol --toggle-mute",
    "on-click-middle": "zeqoncontrol --toggle-eq"
}
```

See [`configs/wm-snippets.md`](configs/wm-snippets.md) for Sway, Niri, River, i3, bspwm, Qtile, and AwesomeWM rules.

---

## Configuration & Files

| Path | Purpose |
| --- | --- |
| `~/.config/zeqoncontrol/config.json` | Theme, display prefs, 150% overdrive flag, locked devices, pinned apps, and per-device EQ profiles |
| `~/.config/zeqoncontrol/dsp.conf` | Generated isolated PipeWire filter-chain config for the 10-band EQ |
| `~/.config/systemd/user/zeqoncontrol-dsp.service` | Persistent user service for the EQ engine |
| `~/.config/systemd/user/zeqoncontrol-guard.service` | Persistent user service for `--daemon` |

You do **not** need to add the GUI window to autostart — the systemd user services start headless on login with your saved config automatically.

---

## Troubleshooting

- **Audio stops or acts odd after experimenting with EQ:**
  Click **BYPASS** in the **EQ** tab (or run `zeqoncontrol --toggle-eq`). If needed, reset PipeWire with:
  ```bash
  systemctl --user restart pipewire wireplumber
  ```
- **Check what services are running:**
  ```bash
  zeqoncontrol --status
  ```
- **Reset all preferences to defaults:**
  Click **RESET DEFAULTS** in **SET**, or delete `~/.config/zeqoncontrol/config.json`.
- **150% Volume Overdrive:**
  Off by default for safety. Enable **ALLOW VOLUME BOOST UP TO 150%** in **SET**. Anything above `100%` turns amber and may clip audio or damage speakers/hearing.
- **Verify tests:**
  ```bash
  cargo test
  ```

---

## Security & Privacy Notes

- No `unsafe` Rust code in `src/`
- No shell invocations (`sh -c`) — external PipeWire/Pulse/systemd commands are executed directly with explicit argument lists
- Node names and systemd `ExecStart` paths written into generated config/unit files are sanitized against control characters, quotes, and directive injection
- No network access, analytics, or background telemetry

---

## License

MIT — see [`LICENSE`](LICENSE).
