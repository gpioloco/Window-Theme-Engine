use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Appearance {
    #[default]
    Dark,
    Light,
}
impl Appearance {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }
}

pub type Rgb = [u8; 3];
pub fn hex([r, g, b]: Rgb) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub enum Photo {
    Canopy,
    Sienna,
    BlueHour,
}

impl Photo {
    pub const ALL: [Self; 3] = [Self::Canopy, Self::Sienna, Self::BlueHour];
    pub fn bytes(self) -> &'static [u8] {
        match self {
            Self::Canopy => include_bytes!("../assets/wallpapers/canopy.jpg"),
            Self::Sienna => include_bytes!("../assets/wallpapers/sienna.jpg"),
            Self::BlueHour => include_bytes!("../assets/wallpapers/blue-hour.jpg"),
        }
    }
    pub fn credit(self) -> &'static str {
        match self {
            Self::Canopy => "Luca Bravo",
            Self::Sienna => "Bernd Dittrich",
            Self::BlueHour => "Felix Rottmann",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Canopy => "Canopy",
            Self::Sienna => "Sienna",
            Self::BlueHour => "Blue Hour",
        }
    }
}

#[derive(Clone, Debug, Hash, Eq, PartialEq, Serialize, Deserialize)]
pub enum Wallpaper {
    Bundled(Photo),
    Local(PathBuf),
}

#[derive(Clone, Copy, Debug, Default, Hash, Eq, PartialEq, Serialize, Deserialize)]
pub struct Effects {
    pub blur: u8,
    pub rain: u8,
    pub grain: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Palette {
    pub background: Rgb,
    pub surface: Rgb,
    pub text: Rgb,
    pub muted: Rgb,
    pub accent: Rgb,
    pub secondary: Rgb,
}
impl Palette {
    pub fn colors(&self) -> [Rgb; 6] {
        [
            self.background,
            self.surface,
            self.muted,
            self.accent,
            self.secondary,
            self.text,
        ]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub wallpaper: Wallpaper,
    pub palette: Palette,
    #[serde(default)]
    pub mode: Appearance,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    alternate_palette: Option<Palette>,
    pub effects: Effects,
    #[serde(default)]
    pub mouse_glow: bool,
    #[serde(default)]
    pub glow: crate::glow::Glow,
    pub desktop: bool,
    #[serde(default)]
    pub pointers: bool,
    pub vscode: bool,
    pub nvim: bool,
    pub glaze: bool,
    #[serde(default)]
    pub rillshift: bool,
    #[serde(default)]
    pub clogger: bool,
    #[serde(default)]
    pub terminal: bool,
    #[serde(default)]
    pub terminal_fit: bool,
    #[serde(default)]
    pub posh: bool,
    #[serde(default)]
    pub chrome: bool,
    #[serde(default)]
    pub firefox: bool,
    pub code_theme: String,
    pub vim_scheme: String,
    pub focused: Option<Rgb>,
    pub unfocused: Option<Rgb>,
}

// The same typed options drive the library-wide controls and saved defaults.
// Theme keeps its original, flat on-disk shape for existing libraries.
macro_rules! component_options {
    ($( $option:ident => $field:ident, $label:literal; )+) => {
        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum ThemeOption { $( $option, )+ }

        impl ThemeOption {
            pub const ALL: &'static [Self] = &[$( Self::$option, )+];
            pub fn label(self) -> &'static str {
                match self { $( Self::$option => $label, )+ }
            }
            pub fn enabled(self, theme: &Theme) -> bool {
                match self { $( Self::$option => theme.$field, )+ }
            }
            pub fn set(self, theme: &mut Theme, enabled: bool) {
                match self { $( Self::$option => theme.$field = enabled, )+ }
            }
        }
    };
}

component_options! {
    Desktop => desktop, "Windows desktop";
    MouseGlow => mouse_glow, "Mouse glow";
    Pointers => pointers, "Frosted glass pointers";
    Code => vscode, "Visual Studio Code";
    Neovim => nvim, "Neovim";
    Clogger => clogger, "Clogger";
    Terminal => terminal, "Windows Terminal colors";
    TerminalFit => terminal_fit, "Fit Terminal to tiled windows";
    Posh => posh, "Oh My Posh";
    Glaze => glaze, "GlazeWM borders";
    Rillshift => rillshift, "Rillshift borders and accent";
    Chrome => chrome, "Chrome";
    Firefox => firefox, "Firefox";
}

impl Theme {
    pub fn preset(photo: Photo) -> Self {
        let (id, colors) = match photo {
            Photo::Canopy => (
                "canopy",
                [0x121B16, 0x27372E, 0xE6EBDA, 0x95A699, 0xA8C588, 0xD4C39C],
            ),
            Photo::Sienna => (
                "sienna",
                [0x221916, 0x402A24, 0xF4E7D6, 0xB59D8F, 0xDE9569, 0xE5C59B],
            ),
            Photo::BlueHour => (
                "blue-hour",
                [0x111B32, 0x243455, 0xE3EAF9, 0x96A7C7, 0x90B6F6, 0xBBB5E4],
            ),
        };
        let [background, surface, text, muted, accent, secondary] =
            colors.map(|c: u32| [(c >> 16) as u8, (c >> 8) as u8, c as u8]);
        Self::new(
            id.into(),
            photo.title().into(),
            Wallpaper::Bundled(photo),
            Palette {
                background,
                surface,
                text,
                muted,
                accent,
                secondary,
            },
        )
    }

    pub fn from_wallpaper(path: &Path, palette: Palette) -> Self {
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let name: String = stem
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(64)
            .collect();
        let name = if name.trim().is_empty() {
            "Wallpaper theme".into()
        } else {
            name
        };
        Self::new(
            format!("custom-{}", crate::unique_id()),
            name,
            Wallpaper::Local(path.to_owned()),
            palette,
        )
    }

    fn new(id: String, name: String, wallpaper: Wallpaper, palette: Palette) -> Self {
        let mut theme = Self {
            id,
            name,
            wallpaper,
            palette,
            mode: Appearance::Dark,
            alternate_palette: None,
            effects: Effects::default(),
            mouse_glow: false,
            glow: Default::default(),
            desktop: true,
            pointers: true,
            vscode: true,
            nvim: true,
            glaze: true,
            rillshift: true,
            clogger: true,
            terminal: true,
            terminal_fit: false,
            posh: false,
            chrome: false,
            firefox: false,
            code_theme: String::new(),
            vim_scheme: String::new(),
            focused: None,
            unfocused: None,
        };
        theme.soften_dark_accents();
        theme
    }
    pub fn soften_dark_accents(&mut self) {
        if self.mode == Appearance::Dark {
            self.alternate_palette
                .get_or_insert_with(|| self.palette.variant(Appearance::Light));
            self.palette.soften_dark_accents();
        } else if let Some(dark) = &mut self.alternate_palette {
            dark.soften_dark_accents();
        }
    }
    pub fn set_mode(&mut self, mode: Appearance) {
        if mode != self.mode {
            let next = self
                .alternate_palette
                .take()
                .unwrap_or_else(|| self.palette.variant(mode));
            self.alternate_palette = Some(std::mem::replace(&mut self.palette, next));
            self.mode = mode;
        }
    }

    pub fn use_wallpaper_colors(&mut self, dark: Palette) {
        let mode = self.mode;
        self.palette = dark;
        self.alternate_palette = None;
        self.mode = Appearance::Dark;
        self.soften_dark_accents();
        self.set_mode(mode);
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.name.trim().is_empty()
                && self.name.chars().count() <= 64
                && !self.name.chars().any(char::is_control),
            "Use a theme name between 1 and 64 characters on one line."
        );
        ensure!(
            self.vim_scheme.len() <= 120
                && self
                    .vim_scheme
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
                && !self.vim_scheme.starts_with('.'),
            "Use a Neovim colorscheme name containing letters, numbers, dots, underscores or hyphens."
        );
        ensure!(
            self.code_theme.len() <= 200 && !self.code_theme.chars().any(char::is_control),
            "Enter a single-line VS Code theme name."
        );
        ensure!(
            [self.effects.blur, self.effects.rain, self.effects.grain]
                .into_iter()
                .all(|v| v <= 100),
            "Effect strength must be between 0 and 100."
        );
        self.glow.validate()?;
        ensure!(
            self.mouse_glow
                || self.desktop
                || self.vscode
                || self.nvim
                || self.clogger
                || self.rillshift
                || self.glaze
                || self.terminal
                || self.terminal_fit
                || self.posh
                || self.chrome
                || self.firefox,
            "Select at least one component."
        );
        Ok(())
    }
}
