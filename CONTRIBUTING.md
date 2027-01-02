# Contribute to Parasol

## Report a problem

If someone has already [reported the problem](https://github.com/TheForgotten69/Parasol/issues), add any new details to that issue. Otherwise, use the [bug form](https://github.com/TheForgotten69/Parasol/issues/new?template=bug_report.yml).

Select the game in Parasol and choose **Game settings** → **Copy Report**. Paste the report into the form. Before you post, remove any private details, especially in the launch options. If you can’t copy a report, include any error message instead.

For a Windows game with mods, it helps to know whether the problem happens without them. Close the game, choose **Launch in safe mode (no mods)** from its menu and tell us what happened.

If you get the same problem with the mod on Windows, ask its authors at [RenoDX](https://github.com/clshortfuse/renodx), [Luma](https://github.com/Filoppi/Luma-Framework) or [ReShade](https://reshade.me).

**Never post security problems in public issues.** On GitHub, use **Security** → **Report a vulnerability** if it’s available.

## Suggest a change

Before you start a large change, open an issue explaining the problem and how you’d solve it. That way we can discuss the idea and avoid doing the same work twice.

## Translate the window

Where you send a translation depends on where the text comes from.

- For Parasol’s own text, edit `crates/app/assets/languages/<code>.json` for your language. You can also fill in translations missing from [RHI](https://github.com/RankFTW/RHI) here.
- For corrections to shared translations, send the fix to RHI. The next `just strings` will overwrite a local fix. This also applies to the phrases Parasol words differently in [tools/reworded.json](tools/reworded.json).

In the JSON file, leave the English on the left and write your translation on the right. Keep placeholders like `{0}` and line breaks (`\n`). You can see how Parasol combines the files in [tools/rhi_strings.py](tools/rhi_strings.py).

## Update a list

For native Linux add-ons, follow [the native add-on instructions](docs/rhi-on-linux.md) and add the entry to `crates/core/assets/lists/native-addons.json`. Windows game data goes to [RHI](https://github.com/RankFTW/RHI).

A tool generates `checksums.json`. Never edit it by hand.

## Change code

Start with the [project rules](AGENTS.md). You’ll need Rust 1.100 or later and `just`. On Debian or Ubuntu, use this command to install the system libraries.

```sh
sudo apt-get install libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libfontconfig-dev
```

To keep development installs away from your games, build from the repository root and run Parasol with a temporary home. The subshell unsets the XDG paths because they would override `HOME`.

```sh
cargo build --release -p parasol-app
(
  unset XDG_DATA_HOME XDG_CONFIG_HOME XDG_CACHE_HOME
  scratch=$(mktemp -d) || exit 1
  HOME="$scratch" target/release/parasol
)
```

Logic and tests go in `crates/core`. Tests must use a temporary home and work regardless of what’s installed on your system.

The interface lives in `crates/app`. Write labels and messages in simple English without apostrophes and pass them through `l()` or `lf()`.

Before opening a pull request, run `just ready`. It checks formatting, runs Clippy with warnings treated as errors and runs the workspace tests.

If you changed a download or an archive reader, also run `just test-downloads`. This downloads real files and installs them in a temporary home.

## Open a pull request

Stick to one subject per pull request and one short line per commit message.

If you changed the window, attach a screenshot. You can save one with `just shot out.png`. Check it for private details before uploading it because the command reads your real library.

If a tool or AI wrote any part of your contribution, tell us which part and confirm that you read and tested it.

By contributing, you agree to license your contribution under [GPL-3.0-or-later](LICENSE).
