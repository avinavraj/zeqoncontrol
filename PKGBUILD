# Maintainer: zeqoncontrol contributors
pkgname=zeqoncontrol
pkgver=0.1.0
pkgrel=1
pkgdesc="Tactile PipeWire audio mixer, Bluetooth codec switcher, VC guard & 10-band equalizer"
arch=('x86_64' 'aarch64')
url="https://github.com/avinavraj/zeqoncontrol"
license=('MIT')
depends=('pipewire' 'wireplumber' 'libpulse' 'libglvnd' 'wayland' 'libxkbcommon' 'libx11')
makedepends=('cargo' 'pkgconf')
source=()
sha256sums=()

build() {
  cd "$startdir"
  export RUSTUP_TOOLCHAIN=stable
  cargo build --release --locked
}

package() {
  cd "$startdir"
  install -Dm755 "target/release/zeqoncontrol" "$pkgdir/usr/bin/zeqoncontrol"
  install -Dm644 "assets/zeqoncontrol.desktop" "$pkgdir/usr/share/applications/zeqoncontrol.desktop"
  install -Dm644 "assets/zeqoncontrol.svg" "$pkgdir/usr/share/icons/hicolor/scalable/apps/zeqoncontrol.svg"
  for s in 32 48 64 128 256 512; do
    install -Dm644 "assets/icons/zeqoncontrol-${s}.png" "$pkgdir/usr/share/icons/hicolor/${s}x${s}/apps/zeqoncontrol.png"
  done
  install -Dm644 "README.md" "$pkgdir/usr/share/doc/$pkgname/README.md"
  install -Dm644 "configs/wm-snippets.md" "$pkgdir/usr/share/doc/$pkgname/wm-snippets.md"
}
