//! The screens' HDR and mode, by Plasma's own `kscreen-doctor`. Other desktops have no such
//! program, and there nothing is offered.

use super::error::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::process::Command;

const DOCTOR: &str = "kscreen-doctor";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Screen {
    pub name: String,
    pub is_main: bool,
    /// None for one that cannot.
    pub hdr: Option<bool>,
    /// `2560x1440@120`.
    pub mode: String,
    pub modes: Vec<String>,
}

fn read(told: &Value) -> Vec<Screen> {
    let outputs = told["outputs"].as_array().into_iter().flatten();
    let on = outputs.filter(|one| one["enabled"] == true && one["connected"] != false);
    let first = |one: &Value| one["priority"].as_u64().unwrap_or(u64::MAX);
    let main = on.clone().map(first).min();
    on.filter_map(|one| {
        let modes = one["modes"].as_array()?;
        let now = modes.iter().find(|m| m["id"] == one["currentModeId"])?;
        let name = |mode: &Value| mode["name"].as_str().map(String::from);
        let mut names: Vec<String> = Vec::new();
        for mode in modes.iter().filter_map(name) {
            if !names.contains(&mode) {
                names.push(mode);
            }
        }
        Some(Screen {
            name: one["name"].as_str()?.to_string(),
            is_main: Some(first(one)) == main,
            hdr: one["hdr"].as_bool(),
            mode: name(now)?,
            modes: names,
        })
    })
    .collect()
}

/// Those switched on now; none where they cannot be asked.
pub fn all() -> Vec<Screen> {
    let told = Command::new(DOCTOR).arg("-j").output();
    let told = told.ok().filter(|told| told.status.success());
    told.and_then(|told| serde_json::from_slice(&told.stdout).ok())
        .map(|told| read(&told))
        .unwrap_or_default()
}

/// What brings a screen from `now` to `then`.
fn changes(now: &Screen, then: &Screen) -> Vec<String> {
    let mut out = Vec::new();
    if now.mode != then.mode {
        out.push(format!("output.{}.mode.{}", now.name, then.mode));
    }
    if let (Some(before), Some(after)) = (now.hdr, then.hdr)
        && before != after
    {
        let how = if after { "enable" } else { "disable" };
        // Plasma's own switch turns the wide colours with it.
        out.push(format!("output.{}.wcg.{how}", now.name));
        out.push(format!("output.{}.hdr.{how}", now.name));
    }
    out
}

/// Changes the screens at once, those that are not so yet.
pub fn set(wanted: &[Screen]) -> Result<()> {
    let now = all();
    let changes: Vec<String> = wanted
        .iter()
        .filter_map(|then| Some(changes(now.iter().find(|s| s.name == then.name)?, then)))
        .flatten()
        .collect();
    if changes.is_empty() {
        return Ok(());
    }
    match Command::new(DOCTOR).args(changes).status() {
        Ok(done) if done.success() => Ok(()),
        Ok(_) => Err(Error::refused(
            "The desktop could not change the display settings",
        )),
        Err(e) => Err(Error::file(Path::new(DOCTOR), e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn screens_are_read_and_only_what_differs_is_changed() {
        let mode = |id: &str, name: &str| json!({"id": id, "name": name});
        let screen = |name: &str, priority: u32| {
            json!({"name": name, "enabled": true, "connected": true, "priority": priority,
                "hdr": false, "currentModeId": "2",
                "modes": [mode("1", "1920x1080@60"), mode("2", "3840x2160@120"),
                          mode("3", "3840x2160@120")]})
        };
        let off = json!({"name": "C", "enabled": false, "modes": []});
        let read = read(&json!({"outputs": [screen("A", 2), screen("B", 1), off]}));
        assert_eq!(read.len(), 2);
        assert!(!read[0].is_main && read[1].is_main);
        assert_eq!(read[1].mode, "3840x2160@120");
        assert_eq!(read[1].modes.len(), 2);
        let then = Screen {
            hdr: Some(true),
            mode: "1920x1080@60".into(),
            ..read[1].clone()
        };
        assert_eq!(
            changes(&read[1], &then),
            [
                "output.B.mode.1920x1080@60",
                "output.B.wcg.enable",
                "output.B.hdr.enable"
            ]
        );
        assert!(changes(&then, &then).is_empty());
    }
}
