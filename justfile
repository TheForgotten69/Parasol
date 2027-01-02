default:
    @just --list --unsorted

# Build and open Parasol
run:
    cargo run --release -q -p parasol-app

# What Parasol finds on this computer, changing nothing
scan:
    cargo run --release -q -p parasol-core --example scan

# The window's picture with no window shown: `just shot out.png Stellaris 1280x840 Shaders`
[positional-arguments]
shot out *args:
    cargo run --release -q -p parasol-app --example shot -- "$@"

lint:
    cargo fmt --check
    cargo clippy --release -q --workspace --all-targets -- -D warnings

test *filter:
    cargo test --release --workspace -q {{filter}}

# Every component downloaded for real, into a scratch home; with GITHUB_TOKEN set, GitHub answers more often
test-downloads:
    cargo test --release -q -p parasol-core -- --ignored --nocapture real_downloads

# The copies of every list that Parasol uses until it has read the newest
lists:
    #!/usr/bin/env bash
    set -euo pipefail
    raw=https://raw.githubusercontent.com
    get() { curl -sSfL --output-dir "crates/core/assets/$1" -O "$raw/$2"; }
    for file in manifest-v2.json dlss_manifest.json optiscaler_presets.json; do
        get rhi "RankFTW/RHI/main/$file"
    done
    get rhi RankFTW/RHI/main/RenoDXCommander/Services/ShaderPackService.cs
    for file in RenoDXdb.json RenoDXdb-unreal.json RenoDXdb-unity.json; do
        get rhi "RankFTW/rhi-repo/main/database/$file"
    done
    for file in EffectPackages.ini Addons.ini; do
        get lists "crosire/reshade-shaders/list/$file"
    done
    tools/checksums.py crates/core/assets/lists/checksums.json

# RHI's translations of the words Parasol has from it; lists those only Parasol says
strings:
    rm -rf target/rhi
    git clone -q --depth 1 --filter=blob:none --sparse https://github.com/RankFTW/RHI target/rhi
    git -C target/rhi sparse-checkout set RenoDXCommander/Languages
    tools/rhi_strings.py target/rhi/RenoDXCommander/Languages crates/app/assets/languages

# This build in the applications menu; Wayland takes a window's icon from there
desktop:
    cargo build --release -q -p parasol-app
    install -Dm644 crates/app/assets/parasol.svg ~/.local/share/icons/hicolor/scalable/apps/parasol.svg
    mkdir -p ~/.local/share/applications
    sed 's|^Exec=.*|Exec="{{justfile_directory()}}/target/release/parasol"|' crates/app/assets/parasol.desktop > ~/.local/share/applications/parasol.desktop

# The website and its guide, shown in the browser as it is edited; needs mdbook
site:
    mdbook serve --open site

# An AppImage, into target/packages
package:
    packaging/appimage.sh

# Cargo never removes old builds: those of Parasol itself go after three days
prune:
    find target/*/incremental target/*/build/parasol-* -mindepth 1 -maxdepth 1 -type d -mtime +2 -exec rm -rf {} + 2>/dev/null || true

ready: lint test prune
