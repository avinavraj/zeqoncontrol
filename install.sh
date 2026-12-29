#!/usr/bin/env bash
set -euo pipefail

REPO_DIR="$(cd "$(dirname "$0")" && pwd)"
BIN_SRC="$REPO_DIR/target/release/zeqoncontrol"
ASSETS_DIR="$REPO_DIR/assets"

if [[ ! -x "$BIN_SRC" ]]; then
  echo "Release binary not found. Building first..."
  cargo build --release --offline
fi

mkdir -p "$HOME/.local/bin" \
         "$HOME/.local/share/applications" \
         "$HOME/.local/share/icons/hicolor/scalable/apps" \
         "$HOME/.config/systemd/user"

install -m 755 "$BIN_SRC" "$HOME/.local/bin/zeqoncontrol"
sed "s|^Exec=zeqoncontrol$|Exec=$HOME/.local/bin/zeqoncontrol|" \
  "$ASSETS_DIR/zeqoncontrol.desktop" > "$HOME/.local/share/applications/zeqoncontrol.desktop"
chmod 644 "$HOME/.local/share/applications/zeqoncontrol.desktop"
install -m 644 "$ASSETS_DIR/zeqoncontrol.svg" "$HOME/.local/share/icons/hicolor/scalable/apps/zeqoncontrol.svg"
for s in 32 48 64 128 256 512; do
  mkdir -p "$HOME/.local/share/icons/hicolor/${s}x${s}/apps"
  install -m 644 "$ASSETS_DIR/icons/zeqoncontrol-${s}.png" "$HOME/.local/share/icons/hicolor/${s}x${s}/apps/zeqoncontrol.png"
done
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" >/dev/null 2>&1 || true
fi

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

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$HOME/.local/share/applications" >/dev/null 2>&1 || true
fi

echo "Installed zeqoncontrol:"
echo "  Binary:   $HOME/.local/bin/zeqoncontrol"
echo "  Desktop:  $HOME/.local/share/applications/zeqoncontrol.desktop"
echo "  Icon:     $HOME/.local/share/icons/hicolor/scalable/apps/zeqoncontrol.svg"
echo "  Service:  zeqoncontrol-guard.service (enabled — keeps locks alive after close)"
echo ""

wm="$(echo "${XDG_CURRENT_DESKTOP:-}${DESKTOP_SESSION:-}" | tr '[:upper:]' '[:lower:]')"
case "$wm" in
  *hyprland*)
    echo "Detected Hyprland — snippet (~/.config/hypr/hyprland.conf):"
    echo "  windowrulev2 = float, class:^(zeqoncontrol)$"
    echo "  windowrulev2 = size 520 790, class:^(zeqoncontrol)$"
    echo "  windowrulev2 = center, class:^(zeqoncontrol)$"
    echo "  bind = SUPER, A, exec, zeqoncontrol"
    ;;
  *sway*)
    echo "Detected Sway — snippet (~/.config/sway/config):"
    echo '  for_window [app_id="zeqoncontrol"] floating enable, resize set 520 790, move position center'
    echo '  bindsym $mod+a exec zeqoncontrol'
    ;;
  *niri*)
    echo "Detected Niri — snippet (~/.config/niri/config.kdl):"
    echo '  window-rule { match app-id="zeqoncontrol"; open-floating true; default-column-width { fixed 520; }; default-window-height { fixed 790; }; }'
    ;;
  *river*)
    echo "Detected River — snippet (~/.config/river/init):"
    echo '  riverctl rule-add -app-id "zeqoncontrol" float'
    ;;
  *i3*)
    echo "Detected i3 — snippet (~/.config/i3/config):"
    echo '  for_window [class="zeqoncontrol"] floating enable, resize set 520 790, move position center'
    ;;
  *)
    echo "See configs/wm-snippets.md for Hyprland, Sway, Niri, River, i3, bspwm, Qtile, Awesome, and Waybar snippets."
    ;;
esac
echo "All WM & Waybar snippets: $REPO_DIR/configs/wm-snippets.md"
