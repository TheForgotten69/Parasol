default:
    @just --list --unsorted

# Build and open Parasol
run:
    cargo run --release -q -p parasol-app

# What Parasol finds on this computer, changing nothing
scan:
    cargo run --release -q -p parasol-core --example scan

# The window's picture with no window shown: `just shot out.png Stellaris 1080x720`
shot out *args:
    cargo run --release -q -p parasol-app --example shot -- {{out}} {{args}}

lint:
    cargo fmt --check
    cargo clippy --release -q --workspace --all-targets -- -D warnings

test *filter:
    cargo test --release --workspace -q {{filter}}

# Every component downloaded for real, into a scratch home
test-downloads:
    cargo test --release -q -p parasol-core -- --ignored real_downloads

# An AppImage, into target/packages
package:
    packaging/appimage.sh

ready: lint test
