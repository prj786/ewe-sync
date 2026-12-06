# Maintainer: scubba
#
# ewe-sync — the ewe account app (RFC-006), native on libewe since 0.19 (it was
# a Tauri app until 0.18; docs/SYNC-LIBEWE.md). No privileged helper:
# everything ewe-sync touches is the user's.

pkgname=ewe-sync
# The git TAG and the pacman pkgver are different strings and always
# will be: a tag may carry -beta, an Arch pkgver may not contain a
# hyphen. Of the legal spellings only 0.12.1beta sorts BELOW the
# eventual 0.12.1 under vercmp. The archive is addressed by the TAG and
# extracts to <repo>-<tag without the leading v>, so the source URL and
# the directory below follow _tag, never pkgver. The release workflow
# rewrites both.
_tag=v0.19.0-beta
pkgver=0.19.0beta
pkgrel=1
pkgdesc="ewe Sync — your ewe account: settings, folders and computers in your own Nextcloud"
arch=('x86_64' 'aarch64')
url="https://github.com/prj786/ewe-sync"
license=('MIT')

depends=(
  'wayland'                   # libewe opens libwayland-client (dlopen)
  'libxkbcommon'              # … and libxkbcommon, for the keyboard
  'python'                    # the ewe tools it drives are Python
  'libsecret'                 # secret-tool — the app password lives in the keyring
  # nextcloudcmd — the two-way folder-sync engine (RFC-006 F2). The package's
  # GUI (/usr/bin/nextcloud) is deliberately NOT part of the desktop: ewe ships
  # a desktop-entry override that hides it, so ewe-sync is the only sync app a
  # user ever sees. The dependency stays because nextcloudcmd ships nowhere
  # else, and writing a two-way sync engine is the Nextcloud client's whole
  # multi-year job (RFC-006, "Folder sync engine").
  'nextcloud-client'
)
optdepends=(
  'ewe: the desktop this is the account app of (ewe-cloud, ewe-conf)'
  'rclone: one-way (upload / download only) folders'
  'vulkan-icd-loader: ICED_BACKEND=wgpu (the default is the tiny-skia software renderer)'
)
makedepends=('rust' 'cargo' 'git')   # git: libewe is a git dependency

# Arch's makepkg LTO breaks linking the `ring` crate's assembly (see Komble's
# PKGBUILD for the full story); Rust-level LTO stays on in Cargo.toml.
options=(!lto !debug)

source=("$pkgname-$pkgver.tar.gz::$url/archive/refs/tags/$_tag.tar.gz")
sha256sums=('SKIP')

build() {
  cd "$srcdir/$pkgname-${_tag#v}"
  cargo build --release --locked -p ewe-sync
}

package() {
  cd "$srcdir/$pkgname-${_tag#v}"

  # one cargo workspace (crates/sync-core, app): one target/
  install -Dm755 target/release/ewe-sync "$pkgdir/usr/bin/ewe-sync"

  install -Dm644 packaging/io.github.prj786.ewe-sync.desktop \
    "$pkgdir/usr/share/applications/io.github.prj786.ewe-sync.desktop"
  for s in 32 64 128 256; do
    install -Dm644 "packaging/icons/hicolor/${s}x${s}/apps/io.github.prj786.ewe-sync.png" \
      "$pkgdir/usr/share/icons/hicolor/${s}x${s}/apps/io.github.prj786.ewe-sync.png"
  done
  install -Dm644 packaging/ewe-sync.svg \
    "$pkgdir/usr/share/icons/hicolor/scalable/apps/io.github.prj786.ewe-sync.svg"

  # Autostart: ewe's session activates graphical-session.target, so a user
  # unit wanted by it starts ewe-sync hidden (no window) at every login. The unit
  # is installed but not enabled — ewe's `ewe-setup` enables it for the user
  # (RFC-006 F3); until then `systemctl --user enable --now ewe-sync.service`.
  install -Dm644 packaging/ewe-sync.service \
    "$pkgdir/usr/lib/systemd/user/ewe-sync.service"

  install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
  # the faces libewe compiles into the binary: Geist is OFL, Lucide ISC
  install -Dm644 packaging/licenses/GEIST-LICENSE "$pkgdir/usr/share/licenses/$pkgname/GEIST-LICENSE"
  install -Dm644 packaging/licenses/LUCIDE-LICENSE "$pkgdir/usr/share/licenses/$pkgname/LUCIDE-LICENSE"
}
