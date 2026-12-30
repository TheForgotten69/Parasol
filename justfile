default:
    @just --list --unsorted

# Build and open Parasol
run:
    cargo run --release -q -p parasol-app

# What Parasol finds on this computer, changing nothing
scan:
    cargo run --release -q -p parasol-core --example scan

# The window's picture with no window shown: `just shot out.png Stellaris 1280x840 Shaders`
shot out *args:
    cargo run --release -q -p parasol-app --example shot -- {{out}} {{args}}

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

# An AppImage, into target/packages
package:
    packaging/appimage.sh

ready: lint test
