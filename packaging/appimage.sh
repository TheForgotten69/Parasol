#!/usr/bin/env bash
# An AppImage in target/packages. Everything a game loads is downloaded into the user's own
# folders, so nothing is left pointing into the image once it closes.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(grep -m1 -E '^version = "' Cargo.toml | cut -d'"' -f2)
profile="${PARASOL_PROFILE:-dist}"
tools=target/packaging/tools
app=target/packaging/AppDir
out=target/packages
tool=linuxdeploy-1-alpha-20251107-1
runtime=runtime-20251108
mkdir -p "$tools" "$out"

# get <name> <address> <sha256>: what is there already is checked too.
get() {
    if [ ! -f "$tools/$1" ]; then
        curl --fail --location --silent --show-error --output "$tools/$1.part" "$2"
        mv "$tools/$1.part" "$tools/$1"
    fi
    echo "$3  $tools/$1" | sha256sum --check --quiet
}
get "$tool" \
    https://github.com/linuxdeploy/linuxdeploy/releases/download/1-alpha-20251107-1/linuxdeploy-x86_64.AppImage \
    c20cd71e3a4e3b80c3483cef793cda3f4e990aca14014d23c544ca3ce1270b4d
# The start of every AppImage, which would be fetched as it is that day otherwise.
get "$runtime" \
    https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
    2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
chmod +x "$tools/$tool"

cargo build --profile "$profile" -p parasol-app
rm -rf "$app"
export LDAI_OUTPUT="$out/Parasol-$version-x86_64.AppImage"
export LDAI_RUNTIME_FILE="$PWD/$tools/$runtime"
export APPIMAGE_EXTRACT_AND_RUN=1 NO_STRIP=1
"$tools/$tool" \
    --appdir "$app" \
    --executable "target/$profile/parasol" \
    --desktop-file crates/app/assets/parasol.desktop \
    --icon-file crates/app/assets/parasol.svg \
    --output appimage
APPIMAGE_EXTRACT_AND_RUN=1 "$LDAI_OUTPUT" --version
echo "$LDAI_OUTPUT"
