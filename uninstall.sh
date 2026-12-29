#!/usr/bin/env bash
set -euo pipefail

if command -v systemctl >/dev/null 2>&1; then
  systemctl --user disable --now zeqoncontrol-dsp.service >/dev/null 2>&1 || true
  systemctl --user disable --now zeqoncontrol-guard.service >/dev/null 2>&1 || true
fi

rm -f "$HOME/.config/systemd/user/zeqoncontrol-dsp.service" \
      "$HOME/.config/systemd/user/zeqoncontrol-guard.service" \
      "$HOME/.local/bin/zeqoncontrol" \
      "$HOME/.local/share/applications/zeqoncontrol.desktop" \
      "$HOME/.local/share/icons/hicolor/scalable/apps/zeqoncontrol.svg"
for s in 32 48 64 128 256 512; do
  rm -f "$HOME/.local/share/icons/hicolor/${s}x${s}/apps/zeqoncontrol.png"
done
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" >/dev/null 2>&1 || true
fi

if command -v systemctl >/dev/null 2>&1; then
  systemctl --user daemon-reload >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$HOME/.local/share/applications" >/dev/null 2>&1 || true
fi

echo "Removed zeqoncontrol binary, services, desktop entry, and icon."
echo "User config left untouched at: $HOME/.config/zeqoncontrol/"
