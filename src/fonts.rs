//! Pinned Nerd Fonts Mono catalog and application-specific font settings.
use serde::Deserialize;
use std::sync::LazyLock;

#[cfg(windows)]
pub mod windows;

#[derive(Deserialize)]
pub struct Font {
    pub label: String,
    pub family: String,
    pub alias: String,
    pub pack: String,
    pub bytes: u64,
    pub symbol_only: bool,
    pub proportional: bool,
    #[cfg(windows)]
    pub classic_family: String,
    #[cfg(windows)]
    pub sha256: String,
    pub faces: Vec<Face>,
}
#[derive(Deserialize)]
pub struct Face {
    pub style: String,
    #[cfg(windows)]
    pub bytes: u64,
    #[cfg(windows)]
    pub file: String,
    #[cfg(windows)]
    pub full: String,
    #[cfg(windows)]
    pub sha256: String,
}

pub const RELEASE: &str = "v3.5.1";

pub static CATALOG: LazyLock<Vec<Font>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../assets/nerd-fonts/catalog.json"))
        .expect("bundled Nerd Fonts catalog")
});

#[derive(Clone, Copy)]
pub struct Targets {
    pub classic_windows: bool,
    pub terminal: bool,
    pub code: bool,
    pub neovim: bool,
}
impl Default for Targets {
    fn default() -> Self {
        Self {
            classic_windows: false,
            terminal: true,
            code: true,
            neovim: true,
        }
    }
}
#[cfg(any(windows, test))]
fn code_settings(input: &str, family: &str, terminal: bool) -> anyhow::Result<String> {
    use crate::config::{jsonc, set};
    use anyhow::Context;
    let (bom, root) = jsonc(input)?;
    let obj = root
        .object_value_or_create()
        .context("Expected VS Code settings to be an object")?;
    let value = format!("'{family}', monospace");
    set(&obj, "editor.fontFamily", value.clone())?;
    if terminal {
        set(&obj, "terminal.integrated.fontFamily", value)?;
    }
    Ok(format!("{bom}{root}"))
}

#[cfg(any(windows, test))]
fn nvim_settings(family: &str) -> String {
    format!(
        "-- Window Theme Engine\nlocal options = vim.o.guifont:match('^[^,:]*(:[^,]*)') or ''\nvim.o.guifont = '{family}' .. options\n"
    )
}

#[cfg(windows)]
pub fn apply(
    root: &std::path::Path,
    font: &Font,
    targets: Targets,
) -> anyhow::Result<crate::apply::Report> {
    use crate::{
        apply::{Report, edit_settings, restore_point, terminal_settings},
        restore::Component,
    };
    use anyhow::Context;
    let base = directories::BaseDirs::new().context("Locate Windows application data")?;
    let mut point = restore_point(root)?;
    let mut report = Report::default();
    let installed = windows::install(root, &mut point, font)
        .with_context(|| format!("Install {} for this Windows account", font.label))?;
    report.record("Windows font installation", Ok(installed));
    if font.symbol_only {
        return Ok(report);
    }
    if targets.classic_windows {
        report.record(
            "Classic Windows text",
            windows::apply_text(&mut point, &font.classic_family),
        );
    }
    let backups = root.join("backups").join(crate::unique_id());
    if targets.terminal && !font.proportional {
        terminal_settings(
            &mut report,
            &mut point,
            |input| crate::terminal::font(input, &font.family),
            &backups,
            base.data_local_dir(),
        );
    }
    if targets.code {
        let user = base.data_dir().join("Code/User");
        let result = if user.is_dir() {
            edit_settings(
                &mut point,
                Component::Code,
                &user.join("settings.json"),
                &backups,
                "vscode-settings.json",
                |s| code_settings(s, &font.family, !font.proportional),
            )
            .map(|_| {
                if font.proportional {
                    "Set the editor font. Reload the VS Code window."
                } else {
                    "Set the editor and integrated terminal font. Reload the VS Code window."
                }
                .into()
            })
        } else {
            Ok("Skipped. The default VS Code user profile was not found.".into())
        };
        report.record("Visual Studio Code", result);
    }
    if targets.neovim && !font.proportional {
        let result = crate::nvim::locate().and_then(|profile| {
            let Some(profile) = profile else {
                return Ok("Skipped. No Neovim profile found.".into());
            };
            let path = profile.config.join("after/plugin/wte-nerd-font.lua");
            point.write(
                Component::Neovim,
                &path,
                nvim_settings(&font.family).as_bytes(),
            )?;
            Ok(format!(
                "Set guifont in {}. Restart your graphical Neovim client.",
                path.display()
            ))
        });
        report.record("Graphical Neovim", result);
    }
    Ok(report)
}
#[cfg(not(windows))]
pub fn apply(_: &std::path::Path, _: &Font, _: Targets) -> anyhow::Result<crate::apply::Report> {
    anyhow::bail!("Install and apply Nerd Fonts on Windows.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Result;
    #[test]
    fn every_family_has_a_preview_and_an_installable_face() -> Result<()> {
        use std::io::Cursor;
        let mut previews = zip::ZipArchive::new(Cursor::new(include_bytes!(
            "../assets/nerd-fonts/specimens.zip"
        )))?;
        assert_eq!(previews.len(), CATALOG.len());
        for font in CATALOG.iter() {
            assert!(previews.by_name(&format!("{}.png", font.pack))?.size() > 0);
            assert!(!font.faces.is_empty());
            assert!(font.bytes > 0);
            assert!(
                font.family
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b" +.-".contains(&c))
            );
            #[cfg(windows)]
            {
                assert!(font.classic_family.encode_utf16().count() < 32);
                assert!(
                    font.faces
                        .iter()
                        .all(|f| f.file.ends_with(".ttf") || f.file.ends_with(".otf"))
                );
            }
        }
        Ok(())
    }

    #[test]
    fn font_changes_preserve_profile_sizes_comments_and_theme() -> Result<()> {
        let family = &CATALOG[0].family;
        let original =
            "\u{feff}{ // profile\n \"editor.fontSize\": 16, \"workbench.colorTheme\": \"Day\", }";
        let changed = code_settings(original, family, true)?;
        assert!(
            changed.starts_with('\u{feff}')
                && changed.contains("// profile")
                && changed.contains("\"Day\"")
                && changed.contains("16")
        );
        assert_eq!(code_settings(&changed, family, true)?, changed);
        let modern = r#"{"profiles":{"defaults":{"font":{"weight":"bold"}},"list":[{"font":{"face":"Custom","size":17}},{"name":"WSL"}]}}"#;
        let changed = crate::terminal::font(modern, family)?;
        let value: serde_json::Value = serde_json::from_str(&changed)?;
        let profiles = &value["profiles"];
        assert_eq!(profiles["defaults"]["font"]["face"], family.as_str());
        assert_eq!(profiles["defaults"]["font"]["weight"], "bold");
        assert_eq!(profiles["list"][0]["font"]["face"], family.as_str());
        assert_eq!(profiles["list"][0]["font"]["size"], 17);
        assert!(profiles["list"][1].get("font").is_none());
        assert_eq!(changed, crate::terminal::font(&changed, family)?);
        let legacy = crate::terminal::font(r#"{"profiles":[{"fontSize":20}]}"#, family)?;
        assert!(legacy.contains("fontFace") && legacy.contains("20"));
        assert!(!code_settings("{}", family, false)?.contains("terminal.integrated.fontFamily"));
        assert!(nvim_settings(family).contains(family));
        Ok(())
    }
}
