# Contribute to Parasol

## Report a problem

Search [existing issues](https://github.com/TheForgotten69/Parasol/issues) first. If you find the same problem, add any new details there.

For a new bug, use the [bug form](https://github.com/TheForgotten69/Parasol/issues/new?template=bug_report.yml).

1. Select the game in Parasol. Choose **Game settings** → **Copy Report**. If you cannot, include any error message instead.
2. Paste the report into the form and remove private details, especially from launch options.
3. For a modded Windows game, close it and choose **Launch in safe mode (no mods)** from its menu. Say whether the problem persists.

If the same mod problem also happens on Windows, ask the mod authors at [RenoDX](https://github.com/clshortfuse/renodx), [Luma](https://github.com/Filoppi/Luma-Framework) or [ReShade](https://reshade.me).

Keep security problems out of public issues. If available, use **Security** → **Report a vulnerability** on GitHub.

## Suggest a change

Open an issue before you start a large change. Describe the problem and what you want to do. This gives everyone a chance to discuss the idea and avoid duplicate work.

## Translate the window

Edit `crates/app/assets/languages/<code>.json` for your language. Keep the English text on the left and put your translation on the right. Keep placeholders such as `{0}` and line breaks (`\n`).

Parasol uses translations from [RHI](https://github.com/RankFTW/RHI) for shared text. This includes some phrases that Parasol says differently, listed in [tools/reworded.json](tools/reworded.json). Send corrections to shared translations to RHI. The next `just strings` would overwrite a local correction.

Translate Parasol's own text here. You can also fill in translations that RHI lacks for your language. Check [tools/rhi_strings.py](tools/rhi_strings.py) to see how the files are combined.

## Update a list

- Add native Linux add-ons to `crates/core/assets/lists/native-addons.json`. Follow [the native add-on instructions](docs/rhi-on-linux.md).
- Send Windows game data to [RHI](https://github.com/RankFTW/RHI).
- Never edit `checksums.json` by hand. A tool generates it.

## Change code

Read the [project rules](AGENTS.md) before you start.

Install Rust 1.100 or later and `just`. On Debian or Ubuntu, install the system libraries with this command.

```sh
sudo apt-get install libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libfontconfig-dev
```

Keep development installs away from your games. From the repository root, build first. Then start Parasol with a temporary home. The subshell clears the XDG paths that would override `HOME`.

```sh
cargo build --release -p parasol-app
(
  unset XDG_DATA_HOME XDG_CONFIG_HOME XDG_CACHE_HOME
  scratch=$(mktemp -d) || exit 1
  HOME="$scratch" target/release/parasol
)
```

- Put logic and tests in `crates/core`. Tests must use a temporary home and work regardless of what you have installed.
- Keep the interface in `crates/app`. Write labels and messages in simple English without apostrophes. Pass them through `l()` or `lf()`.
- Run `just ready` before you open a pull request. It checks formatting, runs Clippy with warnings as errors and runs the workspace tests.
- If you changed a download or an archive reader, also run `just test-downloads`. It performs real downloads and installs in a temporary home.

## Open a pull request

Keep each pull request to one subject. Write each commit message on one short line. If you changed the window, attach a screenshot. Use `just shot out.png` to save one. This reads your real library. Check the image for private details.

If a tool or AI wrote part of your contribution, say which part and confirm that you read and tested it.

By contributing, you agree to license your contribution under [GPL-3.0-or-later](LICENSE).
