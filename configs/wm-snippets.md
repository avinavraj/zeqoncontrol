# CachyOS Window Manager & Bar Snippets

`zeqoncontrol` runs natively on **both Wayland and X11** (`app_id` / `WM_CLASS` = `zeqoncontrol`), so it works across every CachyOS desktop and window manager.

## Hyprland (`~/.config/hypr/hyprland.conf`)
```ini
windowrulev2 = float, class:^(zeqoncontrol)$
windowrulev2 = size 520 790, class:^(zeqoncontrol)$
windowrulev2 = center, class:^(zeqoncontrol)$
bind = SUPER, A, exec, zeqoncontrol
bind = SUPER SHIFT, M, exec, zeqoncontrol --toggle-mute
bind = SUPER SHIFT, E, exec, zeqoncontrol --toggle-eq
```

## Sway (`~/.config/sway/config`)
```sway
for_window [app_id="zeqoncontrol"] floating enable, resize set 520 790, move position center
bindsym $mod+a exec zeqoncontrol
bindsym $mod+Shift+m exec zeqoncontrol --toggle-mute
bindsym $mod+Shift+e exec zeqoncontrol --toggle-eq
```

## Niri (`~/.config/niri/config.kdl`)
```kdl
window-rule {
    match app-id="zeqoncontrol"
    open-floating true
    default-column-width { fixed 520; }
    default-window-height { fixed 790; }
}

binds {
    Mod+A { spawn "zeqoncontrol"; }
    Mod+Shift+M { spawn "zeqoncontrol" "--toggle-mute"; }
    Mod+Shift+E { spawn "zeqoncontrol" "--toggle-eq"; }
}
```

## River (`~/.config/river/init`)
```sh
riverctl rule-add -app-id "zeqoncontrol" float
riverctl map normal Super A spawn zeqoncontrol
riverctl map normal Super+Shift M spawn "zeqoncontrol --toggle-mute"
riverctl map normal Super+Shift E spawn "zeqoncontrol --toggle-eq"
```

## i3 (`~/.config/i3/config`)
```i3
for_window [class="zeqoncontrol"] floating enable, resize set 520 790, move position center
bindsym $mod+a exec --no-startup-id zeqoncontrol
bindsym $mod+Shift+m exec --no-startup-id zeqoncontrol --toggle-mute
bindsym $mod+Shift+e exec --no-startup-id zeqoncontrol --toggle-eq
```

## bspwm (`~/.config/bspwm/bspwmrc`)
```sh
bspc rule -a zeqoncontrol state=floating rectangle=520x790+0+0 center=on
```

## Qtile (`~/.config/qtile/config.py`)
```python
from libqtile.config import Match
floating_layout = layout.Floating(float_rules=[
    *layout.Floating.default_float_rules,
    Match(wm_class="zeqoncontrol"),
])
```

## AwesomeWM (`~/.config/awesome/rc.lua`)
```lua
{ rule = { class = "zeqoncontrol" },
  properties = { floating = true, placement = awful.placement.centered } },
```

## Waybar (Hyprland / Sway / Niri / River)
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
