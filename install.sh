#!/bin/sh
# Install Conexus.
#
# This repository is private, so you need a GitHub token that can read it:
#
#   export GITHUB_TOKEN="$(gh auth token)"
#   curl -fsSL -H "Authorization: Bearer $GITHUB_TOKEN" \
#     https://raw.githubusercontent.com/terrancemacgregor/conexus/main/install.sh | sh
#
# It works out which build fits this machine, downloads it from the GitHub
# release, checks it against the published checksum, and puts one file on your
# PATH. Nothing else is touched, and nothing runs as root.
#
# Settings, all optional:
#   GITHUB_TOKEN         A token that can read the repository. Required while
#                        the repository is private. `gh auth token` prints one.
#   CONEXUS_VERSION      A tag such as v0.1.0. The default is the newest release.
#   CONEXUS_INSTALL_DIR  Where to put the binary. The default is ~/.local/bin.
#
# Reading a script before piping it into a shell is a good habit. This one is
# short on purpose.

set -eu

REPO="terrancemacgregor/conexus"
API="https://api.github.com/repos/$REPO"
INSTALL_DIR="${CONEXUS_INSTALL_DIR:-$HOME/.local/bin}"
TOKEN="${GITHUB_TOKEN:-}"

say() { printf '%s\n' "$*"; }
stop() { printf 'install: %s\n' "$*" >&2; exit 1; }

build_it_yourself="Build it yourself instead:
    git clone https://github.com/$REPO.git && cd conexus && cargo install --path ."

for tool in uname tar mkdir sed grep tr; do
    command -v "$tool" >/dev/null 2>&1 || stop "this needs $tool, and it is not here."
done

# curl or wget, whichever is here. Both are asked to follow redirects, because
# a release asset is handed off to a storage server.
if command -v curl >/dev/null 2>&1; then
    get() { # url, accept, output
        if [ -n "$TOKEN" ]; then
            curl -fsSL -H "Authorization: Bearer $TOKEN" -H "Accept: $2" "$1" -o "$3" 2>/dev/null
        else
            curl -fsSL -H "Accept: $2" "$1" -o "$3" 2>/dev/null
        fi
    }
elif command -v wget >/dev/null 2>&1; then
    get() {
        if [ -n "$TOKEN" ]; then
            wget -q --header="Authorization: Bearer $TOKEN" --header="Accept: $2" -O "$3" "$1"
        else
            wget -q --header="Accept: $2" -O "$3" "$1"
        fi
    }
else
    stop "this needs curl or wget, and neither is here."
fi

json() { get "$1" "application/vnd.github+json" "$2"; }

# Which build fits this machine.
os="$(uname -s)"
arch="$(uname -m)"
case "$os/$arch" in
    Darwin/arm64)              target="aarch64-apple-darwin" ;;
    Darwin/x86_64)             target="x86_64-apple-darwin" ;;
    Linux/x86_64|Linux/amd64)  target="x86_64-unknown-linux-gnu" ;;
    Linux/aarch64|Linux/arm64) target="aarch64-unknown-linux-gnu" ;;
    *) stop "there is no build for $os on $arch yet. $build_it_yourself" ;;
esac

work="$(mktemp -d)"
# Whatever happens next, do not leave a pile of files behind.
trap 'rm -rf "$work"' EXIT INT TERM

# The release. Asking for the newest is the default; a named one is exact.
if [ -n "${CONEXUS_VERSION:-}" ]; then
    where="$API/releases/tags/$CONEXUS_VERSION"
else
    say "Looking up the newest release."
    where="$API/releases/latest"
fi

if ! json "$where" "$work/release.json"; then
    if [ -z "$TOKEN" ]; then
        stop "cannot read $REPO.
This repository is private, so a token is needed:
    export GITHUB_TOKEN=\"\$(gh auth token)\"
Then run this again."
    fi
    stop "cannot find that release in $REPO.
Check the token can read the repository, and that the version exists at
    https://github.com/$REPO/releases
$build_it_yourself"
fi

# One asset per line, so a name can be matched to the id that fetches it. A
# private release asset cannot be downloaded by its plain address: it has to be
# asked for through the API, by id.
assets() {
    tr -d '\n\r' < "$work/release.json" \
        | sed -e 's/[[:space:]][[:space:]]*/ /g' -e 's/ *: */:/g' -e 's/{ */{/g' -e 's/, */,/g' \
        | sed 's/{"url":/\
{"url":/g'
}

asset_id() {
    assets | grep -F "\"name\":\"$1\"" \
        | sed -n 's/^{"url":"[^"]*","id":\([0-9][0-9]*\).*/\1/p' \
        | head -n 1
}

version="${CONEXUS_VERSION:-}"
if [ -z "$version" ]; then
    version="$(tr -d '\n\r' < "$work/release.json" \
        | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)"
    [ -n "$version" ] || stop "that release has no tag name. $build_it_yourself"
fi

archive="conexus-${version}-${target}.tar.gz"
say "Installing Conexus $version for $target."

id="$(asset_id "$archive")"
[ -n "$id" ] || stop "$version has no build for $target.
What it does have:
$(assets | sed -n 's/.*"name":"\(conexus-[^"]*\)".*/    \1/p')
$build_it_yourself"

get "$API/releases/assets/$id" "application/octet-stream" "$work/$archive" \
    || stop "cannot download $archive."

# Check what arrived is what was published. A download that fails this is
# thrown away, not installed.
sums_id="$(asset_id "SHA256SUMS")"
if [ -n "$sums_id" ] && get "$API/releases/assets/$sums_id" "application/octet-stream" "$work/SHA256SUMS"; then
    if command -v sha256sum >/dev/null 2>&1; then
        sum="$(sha256sum "$work/$archive" | cut -d' ' -f1)"
    elif command -v shasum >/dev/null 2>&1; then
        sum="$(shasum -a 256 "$work/$archive" | cut -d' ' -f1)"
    else
        sum=""
        say "No sha256sum or shasum here, so the download cannot be checked."
    fi
    if [ -n "$sum" ]; then
        want="$(sed -n "s/^\([0-9a-f]\{64\}\)[[:space:]][[:space:]*]*$archive\$/\1/p" \
            "$work/SHA256SUMS" | head -n 1)"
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
