#!/bin/sh
# Install Conexus.
#
#   curl -fsSL https://raw.githubusercontent.com/terrancemacgregor/conexus/main/install.sh | sh
#
# It works out which build fits this machine, downloads it from the GitHub
# release, checks it against the published checksum, and puts one file on your
# PATH. Nothing else is touched, and nothing runs as root.
#
# Settings, all optional:
#   CONEXUS_VERSION      A tag such as v0.1.0. The default is the newest release.
#   CONEXUS_INSTALL_DIR  Where to put the binary. The default is ~/.local/bin.
#   GITHUB_TOKEN         Needed only while this repository is private.
#
# Reading a script before piping it into a shell is a good habit. This one is
# short on purpose.

set -eu

REPO="terrancemacgregor/conexus"
INSTALL_DIR="${CONEXUS_INSTALL_DIR:-$HOME/.local/bin}"

say() { printf '%s\n' "$*"; }
stop() { printf 'install: %s\n' "$*" >&2; exit 1; }

need() {
    command -v "$1" >/dev/null 2>&1 || stop "this needs $1, and it is not here."
}

need uname
need tar
need mkdir

# curl or wget, whichever is here.
if command -v curl >/dev/null 2>&1; then
    fetch() { curl -fsSL ${AUTH:+-H "Authorization: Bearer $GITHUB_TOKEN"} "$1" -o "$2"; }
    read_url() { curl -fsSL ${AUTH:+-H "Authorization: Bearer $GITHUB_TOKEN"} "$1"; }
elif command -v wget >/dev/null 2>&1; then
    fetch() { wget -q ${AUTH:+--header="Authorization: Bearer $GITHUB_TOKEN"} -O "$2" "$1"; }
    read_url() { wget -qO- ${AUTH:+--header="Authorization: Bearer $GITHUB_TOKEN"} "$1"; }
else
    stop "this needs curl or wget, and neither is here."
fi

AUTH=""
[ -n "${GITHUB_TOKEN:-}" ] && AUTH="yes"

# Which build fits this machine.
os="$(uname -s)"
arch="$(uname -m)"
case "$os/$arch" in
    Darwin/arm64)          target="aarch64-apple-darwin" ;;
    Darwin/x86_64)         target="x86_64-apple-darwin" ;;
    Linux/x86_64|Linux/amd64) target="x86_64-unknown-linux-gnu" ;;
    Linux/aarch64|Linux/arm64) target="aarch64-unknown-linux-gnu" ;;
    *)
        stop "there is no build for $os on $arch yet. Build it yourself with:
    git clone https://github.com/$REPO.git && cd conexus && cargo install --path ."
        ;;
esac

# Which version. Asking for the newest is the default; a named one is exact.
version="${CONEXUS_VERSION:-}"
if [ -z "$version" ]; then
    need sed
    say "Looking up the newest release."
    version="$(read_url "https://api.github.com/repos/$REPO/releases/latest" 2>/dev/null \
        | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' \
        | head -n 1)"
    [ -n "$version" ] || stop "cannot find a release for $REPO.
If the repository is private, set GITHUB_TOKEN and try again.
If nothing is published yet, build it yourself with:
    git clone https://github.com/$REPO.git && cd conexus && cargo install --path ."
fi

archive="conexus-${version}-${target}.tar.gz"
base="https://github.com/$REPO/releases/download/$version"

say "Installing Conexus $version for $target."

work="$(mktemp -d)"
# Whatever happens next, do not leave a pile of files behind.
trap 'rm -rf "$work"' EXIT INT TERM

fetch "$base/$archive" "$work/$archive" \
    || stop "cannot download $archive.
Check that $version has a build for $target at
    https://github.com/$REPO/releases"

# Check what arrived is what was published. A download that fails this is
# thrown away, not installed.
if fetch "$base/SHA256SUMS" "$work/SHA256SUMS" 2>/dev/null; then
    if command -v sha256sum >/dev/null 2>&1; then
        sum="$(sha256sum "$work/$archive" | cut -d' ' -f1)"
    elif command -v shasum >/dev/null 2>&1; then
        sum="$(shasum -a 256 "$work/$archive" | cut -d' ' -f1)"
    else
        sum=""
        say "No sha256sum or shasum here, so the download cannot be checked."
    fi
    if [ -n "$sum" ]; then
        want="$(grep " \*\{0,1\}$archive\$" "$work/SHA256SUMS" | cut -d' ' -f1 | head -n 1)"
        [ -n "$want" ] || stop "$archive is not named in SHA256SUMS."
        [ "$sum" = "$want" ] || stop "the download does not match its checksum.
    published $want
    arrived   $sum
Nothing was installed."
        say "Checksum matches."
    fi
else
    say "No SHA256SUMS in this release, so the download cannot be checked."
fi

tar -xzf "$work/$archive" -C "$work"
binary="$(find "$work" -type f -name conexus -perm -u+x | head -n 1)"
[ -n "$binary" ] || stop "there is no conexus binary inside $archive."

mkdir -p "$INSTALL_DIR"
# Write beside the target and move into place, so a half written file can never
# end up being the one on your PATH.
cp "$binary" "$INSTALL_DIR/conexus.new"
chmod +x "$INSTALL_DIR/conexus.new"
mv -f "$INSTALL_DIR/conexus.new" "$INSTALL_DIR/conexus"

say ""
say "Conexus is at $INSTALL_DIR/conexus"

case ":${PATH}:" in
    *":$INSTALL_DIR:"*)
        say "Run \`conexus --help\` to see what it does."
        ;;
    *)
        say ""
        say "$INSTALL_DIR is not on your PATH. Add this to your shell profile:"
        say ""
        say "    export PATH=\"$INSTALL_DIR:\$PATH\""
        say ""
        say "Until then, run it as $INSTALL_DIR/conexus --help"
        ;;
esac
