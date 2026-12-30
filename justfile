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

# Every component downloaded for real, into a scratch home
test-downloads:
    cargo test --release -q -p parasol-core -- --ignored --nocapture real_downloads

# RHI's shader packs, read again from its source
lists:
    curl -sSfL -o target/ShaderPackService.cs https://raw.githubusercontent.com/RankFTW/RHI/main/RenoDXCommander/Services/ShaderPackService.cs
    tools/rhi_packs.py target/ShaderPackService.cs crates/core/assets/lists/packs.json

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

# An AppImage, into target/packages
package:
    packaging/appimage.sh

ready: lint test
