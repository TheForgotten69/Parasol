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
mkdir -p "$tools" "$out"

if [ ! -x "$tools/$tool" ]; then
    curl --fail --location --silent --show-error --output "$tools/$tool.part" \
        https://github.com/linuxdeploy/linuxdeploy/releases/download/1-alpha-20251107-1/linuxdeploy-x86_64.AppImage
    chmod +x "$tools/$tool.part"
    mv "$tools/$tool.part" "$tools/$tool"
fi

cargo build --profile "$profile" -p parasol-app
rm -rf "$app"
export LDAI_OUTPUT="$out/Parasol-$version-x86_64.AppImage"
export APPIMAGE_EXTRACT_AND_RUN=1 NO_STRIP=1
"$tools/$tool" \
    --appdir "$app" \
    --executable "target/$profile/parasol" \
    --desktop-file crates/app/assets/parasol.desktop \
    --icon-file crates/app/assets/parasol.svg \
    --output appimage
APPIMAGE_EXTRACT_AND_RUN=1 "$LDAI_OUTPUT" --version
echo "$LDAI_OUTPUT"
