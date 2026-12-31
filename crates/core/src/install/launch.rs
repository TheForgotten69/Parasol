//! Steam's launch options: a shell command with `%command%` where the game goes. Only the
//! variables Parasol owns are changed, and a line it cannot read for certain is refused.

use super::nvapi;
use crate::base::error::{Error, Result};
use crate::games::proton_docs::is_name;
use std::ops::Range;

pub const COMMAND: &str = "%command%";
const OVERRIDES: &str = "WINEDLLOVERRIDES";
const ENABLE: &str = "RESHADE_ENABLE";
const DISABLE: &str = "DISABLE_RESHADE";
const PROFILE: &str = "RESHADE_PROFILE";
/// Proton gives no HDR through X11, so the one needs the other.
const HDR: &str = "PROTON_ENABLE_HDR";
const WAYLAND: &str = "PROTON_ENABLE_WAYLAND";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Native {
    /// Windows' ReShade is installed: both must never load.
    Never,
    Off,
    On(Option<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    /// Without `.dll`: Wine takes its own of these unless told otherwise.
    pub dlls: Vec<String>,
    pub native: Native,
    /// Whether Proton gives the game HDR; none leaves it.
    pub hdr: Option<bool>,
    /// What follows the game; none leaves it.
    pub arguments: Option<String>,
    /// Of DXVK-NVAPI and of Proton. Those Parasol set before and that are not here are taken out.
    pub variables: Vec<(String, String)>,
    /// Taken out, whoever set them.
    pub gone: Vec<String>,
}

#[derive(Debug)]
struct Word {
    at: Range<usize>,
    raw: String,
    /// Without its quotes; none when the shell would work it out while running.
    value: Option<String>,
}

fn words(line: &str) -> Result<Vec<Word>> {
    let refused = |what: &str| Err(Error::refused(format!("The launch options {what}")));
    let mut out = Vec::new();
    let mut chars = line.char_indices().peekable();
    while let Some(&(start, c)) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
            continue;
        }
        let (mut value, mut fixed, mut quote) = (String::new(), true, None);
        let mut end = start;
        while let Some(&(at, c)) = chars.peek() {
            if quote.is_none() && c.is_whitespace() {
                break;
            }
            chars.next();
            end = at + c.len_utf8();
            match (quote, c) {
                (None, '\'' | '"') => quote = Some(c),
                (Some(open), c) if open == c => quote = None,
                (None | Some('"'), '\\') => match chars.next() {
                    Some((at, c)) => {
                        end = at + c.len_utf8();
                        // In quotes a shell takes it away before these alone.
                        if quote.is_some() && !matches!(c, '$' | '`' | '"' | '\\' | '\n') {
                            value.push('\\');
                        }
                        value.push(c);
                    }
                    None => return refused("end in the middle of a word"),
                },
                (None | Some('"'), '$' | '`') => {
                    fixed = false;
                    value.push(c);
                }
                (None, ';' | '|' | '&' | '<' | '>' | '(' | ')') => {
                    return refused("run several commands. Edit them manually");
                }
                (_, c) => value.push(c),
            }
        }
        if quote.is_some() {
            return refused("have an unclosed quotation mark");
        }
        out.push(Word {
            at: start..end,
            raw: line[start..end].to_string(),
            value: fixed.then_some(value),
        });
    }
    Ok(out)
}

fn assigned(word: &str) -> Option<&str> {
    let (name, _) = word.split_once('=')?;
    let mut chars = name.chars();
    let starts = chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    (starts && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')).then_some(name)
}

fn quoted(value: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_-./:=,@+".contains(c);
    match value.chars().all(plain) {
        true => value.to_string(),
        false => format!("'{}'", value.replace('\'', r"'\''")),
    }
}

/// A line whose variables can be changed: `%command%` once, and nothing that clears them.
fn checked(line: &str) -> Result<String> {
    let line = line.trim();
    if line.contains(['\n', '\r']) {
        return Err(Error::refused("The launch options are on several lines"));
    }
    let found = words(line)?;
    let line = match found.iter().filter(|w| w.raw == COMMAND).count() {
        1 if line.matches(COMMAND).count() == 1 => line.to_string(),
        0 if found.is_empty() => COMMAND.to_string(),
        // Steam also takes the game's arguments alone.
        0 if found[0].raw.starts_with(['-', '+']) && !line.contains(COMMAND) => {
            format!("{COMMAND} {line}")
        }
        _ => {
            return Err(Error::refused(
                "The launch options must include %command% exactly once, in place of the game \
                 command",
            ));
        }
    };
    let cleared = words(&line)?
        .iter()
        .take_while(|w| w.raw != COMMAND)
        .any(|w| matches!(w.raw.as_str(), "-i" | "--ignore-environment"));
    match cleared {
        true => Err(Error::refused(
            "The launch options clear the environment. Edit them manually",
        )),
        false => Ok(line),
    }
}

/// The variable's place among those set before the command starts. One set elsewhere, or twice,
/// is refused: which of them the game would see depends on the programs between.
fn variable(line: &str, name: &str) -> Result<Option<Word>> {
    let mut found = Vec::new();
    let mut leading = true;
    for word in words(line)? {
        leading &= assigned(&word.raw).is_some();
        if assigned(&word.raw) == Some(name) {
            found.push((word, leading));
        }
    }
    let mut found = found.into_iter();
    match (found.next(), found.next()) {
        (None, _) => Ok(None),
        (Some((word, true)), None) => Ok(Some(word)),
        _ => Err(Error::refused(format!(
            "The launch options set {name} twice or after another program. Edit it manually"
        ))),
    }
}

fn value(line: &str, name: &str) -> Result<Option<String>> {
    let Some(word) = variable(line, name)? else {
        return Ok(None);
    };
    match word.value {
        Some(value) => Ok(value.split_once('=').map(|(_, v)| v.to_string())),
        None => Err(Error::refused(format!(
            "The shell determines the value of {name} in the launch options. Edit it manually"
        ))),
    }
}

fn set(line: &str, name: &str, value: Option<&str>) -> Result<String> {
    let word = variable(line, name)?;
    let mut out = line.to_string();
    match (word, value) {
        (Some(word), Some(value)) => {
            out.replace_range(word.at, &format!("{name}={}", quoted(value)));
        }
        (Some(word), None) => {
            let rest = &line[word.at.end..];
            let gap = rest.len() - rest.trim_start().len();
            out.replace_range(word.at.start..word.at.end + gap, "");
        }
        (None, Some(value)) => out = format!("{name}={} {line}", quoted(value)),
        (None, None) => {}
    }
    Ok(out)
}

/// `a,b=n;c=` as Wine reads it, in order.
pub(crate) fn overrides(value: &str) -> Vec<(String, String)> {
    value
        .split(';')
        .filter(|entry| !entry.trim().is_empty())
        .flat_map(|entry| {
            let (names, how) = entry.split_once('=').unwrap_or((entry, ""));
            let how = how.trim().to_string();
            names
                .split(',')
                .map(move |name| (name.trim().to_string(), how.clone()))
                .collect::<Vec<_>>()
        })
        .collect()
}

const NATIVE_FIRST: &str = "n,b";

fn bare(name: &str) -> &str {
    name.strip_suffix(".dll").unwrap_or(name)
}

/// The line with what is `wanted`, and the DLLs and variables in it that Parasol added: those of `added` that
/// are wanted no more are taken out, and the user's own stay.
pub fn apply(line: &str, added: &[String], wanted: &Wanted) -> Result<(String, Vec<String>)> {
    let mut out = checked(line)?;
    let before = value(&out, OVERRIDES)?;
    let mut entries = overrides(before.as_deref().unwrap_or_default());
    let is = |name: &str, dll: &str| bare(name).eq_ignore_ascii_case(dll);
    let ours = |dll: &str| added.iter().any(|a| a.eq_ignore_ascii_case(dll));
    let is_wanted = |name: &str| wanted.dlls.iter().any(|dll| is(name, dll));
    entries.retain(|(name, how)| !(ours(bare(name)) && how == NATIVE_FIRST && !is_wanted(name)));
    let mut now_added = Vec::new();
    for dll in &wanted.dlls {
        match entries.iter_mut().find(|(name, _)| is(name, dll)) {
            Some((_, how)) if how.starts_with('n') => {
                if ours(dll) {
                    now_added.push(dll.clone());
                }
            }
            Some((_, how)) => {
                *how = NATIVE_FIRST.into();
                now_added.push(dll.clone());
            }
            None => {
                entries.push((dll.clone(), NATIVE_FIRST.into()));
                now_added.push(dll.clone());
            }
        }
    }
    if entries != overrides(before.as_deref().unwrap_or_default()) {
        let entries: Vec<_> = entries
            .iter()
            .map(|(n, how)| format!("{n}={how}"))
            .collect();
        let joined = entries.join(";");
        out = set(&out, OVERRIDES, (!joined.is_empty()).then_some(&joined))?;
    }
    out = with_native(out, &wanted.native, &wanted.dlls)?;
    let is_wayland_ours = ours(WAYLAND);
    match wanted.hdr {
        Some(true) => {
            out = set(&out, HDR, Some("1"))?;
            if is_wayland_ours || value(&out, WAYLAND)?.as_deref() != Some("1") {
                out = set(&out, WAYLAND, Some("1"))?;
                now_added.push(WAYLAND.into());
            }
        }
        Some(false) => {
            out = set(&out, HDR, None)?;
            if is_wayland_ours {
                out = set(&out, WAYLAND, None)?;
            }
        }
        None if is_wayland_ours => now_added.push(WAYLAND.into()),
        None => {}
    }
    let is_wanted = |name: &str| wanted.variables.iter().any(|(one, _)| one == name);
    // The Wayland one goes with HDR, above.
    let gone = added
        .iter()
        .filter(|name| is_name(name) && *name != WAYLAND);
    for name in gone.filter(|name| !is_wanted(name)).chain(&wanted.gone) {
        out = set(&out, name, None)?;
        now_added.retain(|one| one != name);
    }
    let has_hdr = wanted.hdr == Some(true);
    for (name, wanted) in &wanted.variables {
        if has_hdr && name == WAYLAND {
            continue;
        }
        out = set(&out, name, Some(wanted))?;
        if !now_added.contains(name) {
            now_added.push(name.clone());
        }
    }
    if let Some(wanted) = &wanted.arguments {
        out = with_arguments(&out, wanted)?;
    }
    if out == COMMAND {
        out.clear();
    }
    // Nothing of ours to say: the line stays as the user wrote it.
    if checked(line)? == checked(&out)? {
        out = line.to_string();
    }
    Ok((out, now_added))
}

fn with_native(line: String, native: &Native, ours: &[String]) -> Result<String> {
    let on = value(&line, ENABLE)?.is_some_and(|v| v == "1");
    match native {
        Native::Never if on => Err(Error::refused(
            "The launch options enable native ReShade (RESHADE_ENABLE=1). Remove this setting \
             first. Native ReShade and Windows ReShade must not load together",
        )),
        Native::Never => Ok(line),
        Native::Off => set(&set(&line, ENABLE, None)?, PROFILE, None),
        Native::On(_) if value(&line, DISABLE)?.is_some() => Err(Error::refused(
            "The launch options set DISABLE_RESHADE, which overrides RESHADE_ENABLE",
        )),
        Native::On(profile) => {
            let loads = overrides(&value(&line, OVERRIDES)?.unwrap_or_default());
            let windows = ["dxgi", "d3d9", "opengl32"];
            // OptiScaler can go by such a name, and is not ReShade.
            let is_ours = |name: &str| ours.iter().any(|dll| dll.eq_ignore_ascii_case(name));
            let is_reshade = |name: &str| windows.contains(&name) && !is_ours(name);
            if loads
                .iter()
                .any(|(name, how)| how.starts_with('n') && is_reshade(bare(name)))
            {
                return Err(Error::refused(
                    "The launch options load Windows ReShade (WINEDLLOVERRIDES). Windows ReShade \
                     and native ReShade must not load together",
                ));
            }
            let line = set(&line, PROFILE, profile.as_deref())?;
            set(&line, ENABLE, Some("1"))
        }
    }
}

/// Whether the line switches the native ReShade on.
pub fn has_native(line: &str) -> bool {
    value(line, ENABLE).is_ok_and(|v| v.as_deref() == Some("1"))
}

/// What the line hands the game.
pub fn arguments(line: &str) -> Option<String> {
    let line = checked(line).ok()?;
    let command = words(&line).ok()?.into_iter().find(|w| w.raw == COMMAND)?;
    Some(line[command.at.end..].trim().to_string())
}

fn with_arguments(line: &str, wanted: &str) -> Result<String> {
    // Read once to refuse what would not end where it seems to.
    words(wanted)?;
    let command = words(line)?.into_iter().find(|w| w.raw == COMMAND);
    let command =
        command.ok_or_else(|| Error::refused("The launch options are missing %command%"))?;
    let head = &line[..command.at.end];
    Ok(format!("{head} {}", wanted.trim()).trim_end().to_string())
}

/// The arguments in a line, for a program started without a shell.
pub fn split(line: &str) -> Result<Vec<String>> {
    let words = words(line)?.into_iter();
    words
        .map(|word| {
            word.value
                .ok_or_else(|| Error::refused("A shell is needed to read the launch arguments"))
        })
        .collect()
}

/// The line of these words, each read back as it is here.
pub fn join(words: &[String]) -> String {
    let written = |word: &String| match assigned(word) {
        _ if word == COMMAND => word.clone(),
        _ if word.is_empty() => "''".into(),
        Some(name) => format!("{name}={}", quoted(&word[name.len() + 1..])),
        None => quoted(word),
    };
    words.iter().map(written).collect::<Vec<_>>().join(" ")
}

/// What stands before the game's own command, as it is written: the variables, and the programs
/// it is started through.
pub fn before(line: &str) -> Result<(Vec<String>, Vec<String>)> {
    let words = words(line)?.into_iter().map(|word| word.raw);
    let words: Vec<String> = words.take_while(|raw| raw != COMMAND).collect();
    let set = words.iter().take_while(|raw| assigned(raw).is_some());
    let set = set.count();
    Ok((words[..set].to_vec(), words[set..].to_vec()))
}

/// Whether a variable is for another part of Parasol to set: what is installed, HDR on launch, the
/// native ReShade or the DLSS settings.
pub fn is_kept(name: &str) -> bool {
    [OVERRIDES, ENABLE, DISABLE, PROFILE, HDR].contains(&name) || name.starts_with(nvapi::PREFIX)
}

/// What HDR on launch needs, and the user may set without it.
pub fn is_of_hdr(name: &str) -> bool {
    name == WAYLAND
}

/// Whether the line has Proton give the game HDR.
pub fn has_hdr(line: &str) -> bool {
    value(line, HDR).is_ok_and(|v| v.as_deref() == Some("1"))
}

/// The profile the line gives the native ReShade.
pub fn profile(line: &str) -> Option<String> {
    value(line, PROFILE).ok()?.filter(|name| !name.is_empty())
}

/// The variables alone, for a launcher that has a list of them rather than a command.
pub fn variables(wanted: &Wanted) -> Result<Vec<(String, String)>> {
    let (line, _) = apply("", &[], wanted)?;
    variables_in(&line)
}

/// The line that says what a launcher keeps as a list of variables and the game's arguments.
pub fn line_of(variables: &[(String, String)], arguments: &str) -> String {
    let set = variables
        .iter()
        .filter(|(name, _)| assigned(&format!("{name}=")).is_some())
        .map(|(name, value)| format!("{name}={}", quoted(value)));
    let mut line: Vec<String> = set.collect();
    if !line.is_empty() || !arguments.trim().is_empty() {
        line.push(COMMAND.into());
    }
    line.push(arguments.trim().into());
    line.join(" ").trim_end().to_string()
}

/// The variables a line sets before the game starts.
pub fn variables_in(line: &str) -> Result<Vec<(String, String)>> {
    Ok(words(line)?
        .into_iter()
        .take_while(|word| word.raw != COMMAND)
        .filter_map(|word| {
            // `--width=9` is an option of a program before the game.
            assigned(&word.raw)?;
            let (name, value) = word
                .value?
                .split_once('=')
                .map(|(n, v)| (n.into(), v.into()))?;
            Some((name, value))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wanted(dlls: &[&str], native: Native) -> Wanted {
        Wanted {
            dlls: dlls.iter().map(ToString::to_string).collect(),
            native,
            hdr: None,
            arguments: None,
            variables: Vec::new(),
            gone: Vec::new(),
        }
    }

    #[test]
    fn variables_of_the_driver_come_and_go_and_others_stay() {
        let with = |line: &str, added: &[String], variables: &[(&str, &str)]| {
            let variables = variables.iter();
            let wanted = Wanted {
                variables: variables
                    .map(|(n, v)| (format!("{}{n}", nvapi::PREFIX), v.to_string()))
                    .collect(),
                ..wanted(&[], Native::Off)
            };
            apply(line, added, &wanted).unwrap()
        };
        let own = "DXVK_NVAPI_DRS_MINE=1 mangohud %command% -w";
        let (line, added) = with(own, &[], &[("A", "on"), ("B", "k")]);
        assert_eq!(
            line,
            "DXVK_NVAPI_DRS_B=k DXVK_NVAPI_DRS_A=on DXVK_NVAPI_DRS_MINE=1 mangohud %command% -w"
        );
        let (line, added) = with(&line, &added, &[("B", "l")]);
        assert_eq!(
            line,
            "DXVK_NVAPI_DRS_B=l DXVK_NVAPI_DRS_MINE=1 mangohud %command% -w"
        );
        assert_eq!(with(&line, &added, &[]), (own.into(), Vec::new()));
    }

    fn with(line: &str, dlls: &[&str]) -> String {
        apply(line, &[], &wanted(dlls, Native::Never)).unwrap().0
    }

    #[test]
    fn a_list_of_variables_goes_into_a_line_and_back() {
        let set = [("A", "x y"), ("not a name", "1"), ("B", "$HOME'")];
        let set = set.map(|(name, value)| (name.to_string(), value.to_string()));
        let line = line_of(&set, " -dx12 ");
        assert_eq!(line, r"A='x y' B='$HOME'\''' %command% -dx12");
        assert_eq!(
            variables_in(&line).unwrap(),
            [set[0].clone(), set[2].clone()]
        );
        assert_eq!(arguments(&line).as_deref(), Some("-dx12"));
        assert_eq!(line_of(&[], ""), "");
    }

    #[test]
    fn arguments_are_put_after_the_game() {
        let with = |line: &str, arguments: &str| {
            let wanted = Wanted {
                arguments: Some(arguments.into()),
                ..wanted(&[], Native::Off)
            };
            apply(line, &[], &wanted).unwrap().0
        };
        assert_eq!(with("", "-dx12"), "%command% -dx12");
        assert_eq!(
            with("mangohud %command% -a", "-b 'c d'"),
            "mangohud %command% -b 'c d'"
        );
        assert_eq!(with("%command% -a", ""), "");
        assert_eq!(
            arguments("X=1 %command% -b 'c d'").as_deref(),
            Some("-b 'c d'")
        );
        assert_eq!(arguments("").as_deref(), Some(""));
        assert_eq!(split("-b 'c d'").unwrap(), ["-b", "c d"]);
        assert!(split("$X").is_err());
        let windows = split(r#""Z:\a b\c" "\"\$\\" Z:\\a"#).unwrap();
        assert_eq!(windows, [r"Z:\a b\c", r#""$\"#, r"Z:\a"]);
        let open = Wanted {
            arguments: Some("'".into()),
            ..wanted(&[], Native::Off)
        };
        assert!(apply("", &[], &open).is_err());
    }

    #[test]
    fn hdr_goes_on_and_off_and_leaves_the_users_own() {
        let turn = |line: &str, added: &[String], on| {
            let wanted = Wanted {
                hdr: on,
                ..wanted(&[], Native::Off)
            };
            apply(line, added, &wanted).unwrap()
        };
        let (on, added) = turn("mangohud %command%", &[], Some(true));
        assert!(
            has_hdr(&on) && on.contains("PROTON_ENABLE_WAYLAND=1"),
            "{on}"
        );
        assert_eq!(added, [WAYLAND]);
        assert_eq!(turn(&on, &added, None), (on.clone(), added.clone()));
        assert_eq!(turn(&on, &added, Some(false)).0, "mangohud %command%");
        let mut off = wanted(&[], Native::Never);
        off.hdr = Some(true);
        off.variables = vec![(WAYLAND.into(), "0".into())];
        let (on, _) = apply("PROTON_ENABLE_WAYLAND=0 %command%", &[], &off).unwrap();
        assert!(on.contains("PROTON_ENABLE_WAYLAND=1"), "{on}");

        let theirs = "PROTON_ENABLE_WAYLAND=1 %command%";
        let (on, added) = turn(theirs, &[], Some(true));
        assert!(added.is_empty());
        assert_eq!(turn(&on, &added, Some(false)).0, theirs);
    }

    #[test]
    fn dlls_are_merged_with_the_users() {
        assert_eq!(with("", &["dxgi"]), "WINEDLLOVERRIDES=dxgi=n,b %command%");
        assert_eq!(
            with("gamemoderun %command% -dx12", &["dxgi", "d3dcompiler_47"]),
            "WINEDLLOVERRIDES='dxgi=n,b;d3dcompiler_47=n,b' gamemoderun %command% -dx12"
        );
        assert_eq!(
            with(
                "A=1 WINEDLLOVERRIDES=\"dinput8=n,b;dxgi=b\" %command%",
                &["dxgi"]
            ),
            "A=1 WINEDLLOVERRIDES='dinput8=n,b;dxgi=n,b' %command%"
        );
        assert_eq!(
            with("-windowed", &["dxgi"]),
            "WINEDLLOVERRIDES=dxgi=n,b %command% -windowed"
        );
    }

    #[test]
    fn applying_twice_changes_nothing() {
        for line in [
            "",
            "-w",
            "A='x y'  WINEDLLOVERRIDES=winmm=n,b mangohud %command%",
        ] {
            let want = wanted(&["dxgi", "winmm"], Native::Never);
            let (once, added) = apply(line, &[], &want).unwrap();
            assert_eq!(apply(&once, &added, &want).unwrap(), (once, added));
        }
    }

    #[test]
    fn only_what_was_added_is_taken_out() {
        let line = "WINEDLLOVERRIDES=winmm=n,b %command%";
        let (on, added) = apply(line, &[], &wanted(&["dxgi", "winmm"], Native::Never)).unwrap();
        assert_eq!(added, ["dxgi"]);
        let off = apply(&on, &added, &wanted(&[], Native::Off)).unwrap();
        assert_eq!(off, (line.to_string(), vec![]));
        let (on, added) = apply("", &[], &wanted(&["dxgi"], Native::Never)).unwrap();
        assert_eq!(apply(&on, &added, &wanted(&[], Native::Off)).unwrap().0, "");
    }

    #[test]
    fn the_native_layer_is_switched_on_and_off() {
        let on = |line: &str, profile: Option<&str>| {
            apply(
                line,
                &[],
                &wanted(&[], Native::On(profile.map(String::from))),
            )
        };
        assert_eq!(on("", None).unwrap().0, "RESHADE_ENABLE=1 %command%");
        let (line, _) = on("mangohud %command%", Some("Elden Ring")).unwrap();
        assert_eq!(
            line,
            "RESHADE_ENABLE=1 RESHADE_PROFILE='Elden Ring' mangohud %command%"
        );
        assert!(has_native(&line));
        let off = apply(&line, &[], &wanted(&[], Native::Off)).unwrap().0;
        assert_eq!(off, "mangohud %command%");
    }

    #[test]
    fn both_reshades_are_never_on_together() {
        let native = "RESHADE_ENABLE=1 %command%";
        assert!(apply(native, &[], &wanted(&["dxgi"], Native::Never)).is_err());
        assert!(apply(native, &[], &wanted(&["dxgi"], Native::Off)).is_ok());
        let windows = "WINEDLLOVERRIDES=dxgi=n,b %command%";
        assert!(apply(windows, &[], &wanted(&[], Native::On(None))).is_err());
        // OptiScaler's own, which Parasol put there.
        assert!(apply(windows, &[], &wanted(&["dxgi"], Native::On(None))).is_ok());
        let off = "DISABLE_RESHADE=1 %command%";
        assert!(apply(off, &[], &wanted(&[], Native::On(None))).is_err());
    }

    #[test]
    fn a_line_that_is_not_certain_is_refused() {
        for line in [
            "echo hi; %command%",
            "%command% %command%",
            "mangohud",
            "WINEDLLOVERRIDES=$X %command%",
            "WINEDLLOVERRIDES=a=n WINEDLLOVERRIDES=b=n %command%",
            "mangohud WINEDLLOVERRIDES=a=n %command%",
            "env -i %command%",
            "'%command%",
            "a\n%command%",
        ] {
            assert!(
                apply(line, &[], &wanted(&["dxgi"], Native::Never)).is_err(),
                "{line}"
            );
        }
    }

    #[test]
    fn variables_are_given_apart() {
        let want = wanted(&["dxgi", "d3dcompiler_47"], Native::Never);
        assert_eq!(
            variables(&want).unwrap(),
            [(OVERRIDES.into(), "dxgi=n,b;d3dcompiler_47=n,b".into())]
        );
        assert!(variables(&wanted(&[], Native::Off)).unwrap().is_empty());
    }
}
