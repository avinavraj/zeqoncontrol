#!/usr/bin/env bash
set -euo pipefail

REPO="avinavraj/zeqoncontrol"
BRANCH="main"
VERSION="${ZEQON_VERSION:-latest}"

ARCH="$(uname -m)"
if [[ "$ARCH" != "x86_64" ]]; then
  echo "Prebuilt binary is currently published for x86_64 (detected: $ARCH)."
  echo "Build from source instead:"
  echo "  git clone https://github.com/${REPO}.git && cd zeqoncontrol && cargo build --release && ./install.sh"
  exit 1
fi

for cmd in curl install mktemp; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "Missing required command: $cmd"
    exit 1
  fi
done

if ! command -v wpctl >/dev/null 2>&1 || ! command -v pipewire >/dev/null 2>&1; then
  echo "Warning: PipeWire/WirePlumber tools not detected in PATH."
  echo "Install pipewire, wireplumber, and libpulse/pulseaudio-utils for full functionality."
fi

if [[ "$VERSION" == "latest" ]]; then
  BIN_URL="https://github.com/${REPO}/releases/latest/download/zeqoncontrol-x86_64-linux"
else
  BIN_URL="https://github.com/${REPO}/releases/download/${VERSION}/zeqoncontrol-x86_64-linux"
fi
RAW_BASE="https://raw.githubusercontent.com/${REPO}/${BRANCH}"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "Downloading zeqoncontrol (${VERSION})..."
curl -fsSL "$BIN_URL" -o "$TMP_DIR/zeqoncontrol"
curl -fsSL "${RAW_BASE}/assets/zeqoncontrol.desktop" -o "$TMP_DIR/zeqoncontrol.desktop"
curl -fsSL "${RAW_BASE}/assets/zeqoncontrol.svg" -o "$TMP_DIR/zeqoncontrol.svg"

mkdir -p "$HOME/.local/bin" \
         "$HOME/.local/share/applications" \
         "$HOME/.local/share/icons/hicolor/scalable/apps" \
         "$HOME/.config/systemd/user"

install -m 755 "$TMP_DIR/zeqoncontrol" "$HOME/.local/bin/zeqoncontrol"
sed "s|^Exec=zeqoncontrol$|Exec=$HOME/.local/bin/zeqoncontrol|" \
  "$TMP_DIR/zeqoncontrol.desktop" > "$HOME/.local/share/applications/zeqoncontrol.desktop"
chmod 644 "$HOME/.local/share/applications/zeqoncontrol.desktop"
install -m 644 "$TMP_DIR/zeqoncontrol.svg" "$HOME/.local/share/icons/hicolor/scalable/apps/zeqoncontrol.svg"

for s in 32 48 64 128 256 512; do
  mkdir -p "$HOME/.local/share/icons/hicolor/${s}x${s}/apps"
  if curl -fsSL "${RAW_BASE}/assets/icons/zeqoncontrol-${s}.png" -o "$TMP_DIR/icon-${s}.png" 2>/dev/null; then
    install -m 644 "$TMP_DIR/icon-${s}.png" "$HOME/.local/share/icons/hicolor/${s}x${s}/apps/zeqoncontrol.png"
  fi
done

cat > "$HOME/.config/systemd/user/zeqoncontrol-guard.service" <<EOF
[Unit]
Description=Zeqon Control Background Audio Guard Daemon
After=pipewire.service wireplumber.service
Wants=pipewire.service wireplumber.service

[Service]
Type=simple
ExecStart=$HOME/.local/bin/zeqoncontrol --daemon
Restart=on-failure
RestartSec=2

[Install]
WantedBy=default.target
EOF

if command -v systemctl >/dev/null 2>&1; then
  systemctl --user daemon-reload >/dev/null 2>&1 || true
  systemctl --user enable --now zeqoncontrol-guard.service >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$HOME/.local/share/applications" >/dev/null 2>&1 || true
fi

echo ""
echo "Installed zeqoncontrol successfully!"
echo "  Binary:   $HOME/.local/bin/zeqoncontrol"
echo "  Desktop:  $HOME/.local/share/applications/zeqoncontrol.desktop"
echo "  Icons:    $HOME/.local/share/icons/hicolor/"
echo "  Service:  zeqoncontrol-guard.service (enabled)"
echo ""
echo "Launch from your app launcher (Rofi/Wofi/Fuzzel/Walker) or run:"
echo "  $HOME/.local/bin/zeqoncontrol"
echo ""

wm="$(echo "${XDG_CURRENT_DESKTOP:-}${DESKTOP_SESSION:-}" | tr '[:upper:]' '[:lower:]')"
case "$wm" in
  *hyprland*)
    echo "Hyprland snippet (~/.config/hypr/hyprland.conf):"
    echo "  windowrulev2 = float, class:^(zeqoncontrol)$"
    echo "  windowrulev2 = size 520 790, class:^(zeqoncontrol)$"
    echo "  windowrulev2 = center, class:^(zeqoncontrol)$"
    ;;
  *sway*)
    echo "Sway snippet (~/.config/sway/config):"
    echo '  for_window [app_id="zeqoncontrol"] floating enable, resize set 520 790, move position center'
    ;;
  *niri*)
    echo "Niri snippet (~/.config/niri/config.kdl):"
    echo '  window-rule { match app-id="zeqoncontrol"; open-floating true; default-column-width { fixed 520; }; default-window-height { fixed 790; }; }'
    ;;
  *river*)
    echo "River snippet (~/.config/river/init):"
    echo '  riverctl rule-add -app-id "zeqoncontrol" float'
    ;;
  *i3*)
    echo "i3 snippet (~/.config/i3/config):"
    echo '  for_window [class="zeqoncontrol"] floating enable, resize set 520 790, move position center'
    ;;
esac
echo "All WM & Waybar snippets: https://github.com/${REPO}/blob/${BRANCH}/configs/wm-snippets.md"
