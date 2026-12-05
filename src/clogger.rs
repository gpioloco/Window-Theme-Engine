//! Clogger reloads its JSON settings when the file changes.
use crate::{
    apply::edit_settings,
    palette::{mix, readable},
    restore::{Component, RestorePoint},
    theme::{Appearance, Palette, Theme, hex},
};
use anyhow::{Context, Result};
use serde_json::Value;
use std::path::Path;

fn colors(p: &Palette) -> [(&'static str, String); 11] {
    let selected = mix(p.surface, p.accent, 0.35);
    [
        ("background", p.background),
        ("surface", p.surface),
        ("raised", mix(p.surface, p.text, 0.08)),
        ("border", mix(p.surface, p.muted, 0.35)),
        ("text", readable(p.text, p.background)),
        ("secondary", readable(mix(p.text, p.muted, 0.55), p.surface)),
        ("muted", readable(p.muted, p.surface)),
        ("accent", readable(p.accent, p.surface)),
        ("selection", selected),
        (
            "error",
            readable(mix([218, 94, 90], p.secondary, 0.12), selected),
        ),
        (
            "warning",
            readable(mix([208, 151, 55], p.secondary, 0.12), selected),
        ),
    ]
    .map(|(key, rgb)| (key, hex(rgb)))
}

pub fn apply(
    point: &mut RestorePoint,
    path: &Path,
    backups: &Path,
    theme: &Theme,
) -> Result<String> {
    if !path.try_exists()? {
        return Ok(format!(
            "Skipped. Open Clogger once to create {}.",
            path.display()
        ));
    }
    let changed = edit_settings(
        point,
        Component::Clogger,
        path,
        backups,
        "clogger-settings.json",
        |input| {
            let mut settings: Value =
                serde_json::from_str(input).context("Read Clogger settings")?;
            let mut updated = theme.clone();
            for (key, mode) in [("dark", Appearance::Dark), ("light", Appearance::Light)] {
                let target = settings
                    .get_mut(key)
                    .and_then(Value::as_object_mut)
                    .with_context(|| format!("Expected a {key} palette in Clogger settings"))?;
                updated.set_mode(mode);
                for (role, color) in colors(&updated.palette) {
                    target.insert(role.into(), color.into());
                }
            }
            settings["theme"] = theme.mode.label().to_ascii_lowercase().into();
            Ok(serde_json::to_string_pretty(&settings)? + "\n")
        },
    )?;
    Ok(if changed {
        "Updated both palettes and selected the theme mode. Clogger reloads them automatically."
    } else {
        "Clogger already uses these colors."
    }
    .into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{apply, theme::Photo};
    use std::fs;

    #[test]
    fn switching_themes_preserves_rules_and_restores_the_first_file() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let path = root.join("settings.json");
        let backups = root.join("backups");
        let mut point = RestorePoint::load(root)?;
        let mut t = Theme::preset(Photo::Sienna);
        assert!(apply(&mut point, &path, &backups, &t)?.contains("Skipped"));
        assert!(!path.exists());
        let original = r##"{"theme":"dark","dark":{"future":7},"light":{},"rules":[{"effect":"color","color":"#123456"}],"auto_scroll":false,"show_details":false}"##;
        fs::write(&path, original)?;
        apply(&mut point, &path, &backups, &t)?;
        t.set_mode(Appearance::Light);
        t.palette.accent = [72, 43, 106];
        apply(&mut point, &path, &backups, &t)?;
        let v: Value = serde_json::from_slice(&fs::read(&path)?)?;
        assert_eq!(v["theme"], "light");
        assert_eq!(v["light"]["accent"], "#482B6A");
        assert_eq!(v["light"].as_object().unwrap().len(), 11);
        assert_eq!(
            v["dark"]["background"],
            hex(Theme::preset(Photo::Sienna).palette.background)
        );
        assert_eq!(v["dark"]["future"], 7);
        assert_eq!(v["rules"][0]["color"], "#123456");
        assert_eq!(v["auto_scroll"], false);
        assert_eq!(v["show_details"], false);
        assert!(apply(&mut point, &path, &backups, &t)?.contains("already"));
        assert!(apply::restore(root)?.entries.iter().all(|e| !e.error));
        assert_eq!(fs::read_to_string(&path)?, original);
        fs::write(&path, r#"{"dark":{},"light":17}"#)?;
        assert!(apply(&mut point, &path, &backups, &t).is_err());
        assert_eq!(fs::read_to_string(&path)?, r#"{"dark":{},"light":17}"#);
        Ok(())
    }
}
