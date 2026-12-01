use super::*;
use crate::fonts::{CATALOG, RELEASE, Targets};

#[derive(Default)]
pub(super) struct FontBrowser {
    search: String,
    selected: usize,
    targets: Targets,
    specimen: Option<(usize, TextureHandle)>,
    installed: Option<(usize, bool)>,
}

impl FontBrowser {
    pub(super) fn refresh(&mut self) {
        self.installed = None;
    }

    fn collection(&mut self, ui: &mut Ui, height: f32) -> bool {
        ui.label(title("Nerd Fonts", 24.0));
        ui.add(
            TextEdit::singleline(&mut self.search)
                .hint_text("Search families…")
                .desired_width(f32::INFINITY),
        );
        let normalize = |s: &str| s.to_lowercase().split_whitespace().collect::<String>();
        let search = normalize(self.search.trim());
        let matches: Vec<_> = CATALOG
            .iter()
            .enumerate()
            .filter(|(_, f)| {
                [&f.label, &f.family, &f.alias, &f.pack]
                    .iter()
                    .any(|s| normalize(s).contains(&search))
            })
            .collect();
        ui.horizontal_wrapped(|ui| {
            ui.label(muted(if matches.len() == 1 {
                "1 family".into()
            } else {
                format!("{} families", matches.len())
            }));
            ui.hyperlink_to(
                format!("Official catalog · {RELEASE}"),
                "https://www.nerdfonts.com/font-downloads",
            );
        });
        if matches.is_empty() {
            ui.label(muted("No matching families"));
            return false;
        }
        if !matches.iter().any(|(i, _)| *i == self.selected) {
            self.selected = matches[0].0;
        }
        ScrollArea::vertical()
            .id_salt("font-list")
            .max_height(height)
            .min_scrolled_height(height)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                for (i, f) in matches {
                    let selected = self.selected == i;
                    let ink = if selected {
                        ui.visuals().selection.stroke.color
                    } else {
                        ui.visuals().text_color()
                    };
                    let button = Button::selectable(selected, RichText::new(&f.label).color(ink));
                    if ui
                        .add_sized([ui.available_width(), CONTROL_HEIGHT], button)
                        .clicked()
                    {
                        self.selected = i;
                    }
                }
            });
        true
    }

    fn details(&mut self, ui: &mut Ui, busy: bool) -> bool {
        let f = &CATALOG[self.selected];
        ui.label(title(&f.label, 28.0));
        ui.label(muted(&f.family));
        if self
            .specimen
            .as_ref()
            .is_none_or(|(index, _)| *index != self.selected)
        {
            use std::io::{Cursor, Read};
            let mut archive = zip::ZipArchive::new(Cursor::new(include_bytes!(
                "../../assets/nerd-fonts/specimens.zip"
            )))
            .expect("bundled font previews");
            let mut bytes = Vec::new();
            archive
                .by_name(&format!("{}.png", f.pack))
                .expect("catalog font preview")
                .read_to_end(&mut bytes)
                .expect("read bundled preview");
            let pixels = image::load_from_memory(&bytes)
                .expect("font specimen PNG")
                .into_rgba8();
            let image = ColorImage::from_rgba_unmultiplied(
                [pixels.width() as _, pixels.height() as _],
                &pixels,
            );
            self.specimen = Some((
                self.selected,
                ui.ctx()
                    .load_texture(&f.pack, image, TextureOptions::LINEAR),
            ));
        }
        let texture = &self.specimen.as_ref().unwrap().1;
        Frame::new()
            .fill(ui.visuals().extreme_bg_color)
            .corner_radius(5)
            .inner_margin(16)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                let w = ui.available_width().min(600.0);
                let (rect, _) = ui.allocate_exact_size(vec2(w, w * 176.0 / 1000.0), Sense::hover());
                ui.painter().image(
                    texture.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                    ui.visuals().text_color(),
                );
            });
        let styles = f
            .faces
            .iter()
            .map(|s| {
                if s.style == "BoldItalic" {
                    "Bold Italic"
                } else {
                    s.style.as_str()
                }
            })
            .collect::<Vec<_>>()
            .join(" · ");
        let size = f.bytes as f64 / 1_048_576.0;
        if self
            .installed
            .is_none_or(|(index, _)| index != self.selected)
        {
            #[cfg(windows)]
            let available = crate::fonts::windows::installed(f);
            #[cfg(not(windows))]
            let available = false;
            self.installed = Some((self.selected, available));
        }
        let installed = self.installed.is_some_and(|(_, available)| available);
        ui.horizontal_wrapped(|ui| {
            ui.label(muted(format!(
                "{styles}   ·   {size:.1} MiB download{}",
                if installed { "   ·   Installed" } else { "" }
            )));
            ui.hyperlink_to(
                "All variants (.zip)",
                format!(
                    "https://github.com/ryanoasis/nerd-fonts/releases/download/{RELEASE}/{}.zip",
                    f.pack
                ),
            );
        });
        ui.separator();
        if f.symbol_only {
            ui.label(muted("Symbols contains icons only. Install it as a fallback font for applications that support one."));
        } else {
            ui.label(title("Apply font to", 18.0));
            ui.checkbox(
                &mut self.targets.code,
                if f.proportional {
                    "VS Code editor"
                } else {
                    "VS Code editor and integrated terminal"
                },
            );
            if f.proportional {
                ui.label(muted("This family uses proportional spacing. Choose a monospaced family for terminal and graphical Neovim use."));
            } else {
                ui.checkbox(
                    &mut self.targets.terminal,
                    "Windows Terminal, including terminal Neovim",
                );
                ui.checkbox(&mut self.targets.neovim, "Graphical Neovim");
            }
            ui.checkbox(
                &mut self.targets.classic_windows,
                "Classic Windows menus and title bars",
            );
            ui.label(muted(
                "Modern Windows surfaces such as Start and Settings use their own fonts.",
            ));
        }
        ui.add_space(4.0);
        let install_only = f.symbol_only
            || !(self.targets.code
                || self.targets.classic_windows
                || (!f.proportional && (self.targets.terminal || self.targets.neovim)));
        let label = match (busy, installed) {
            (true, _) => "Working…",
            (false, true) if install_only => "Already installed",
            (false, true) => "Apply installed font",
            (false, false) if install_only => "Download and install",
            (false, false) => "Download and apply",
        };
        ui.add_enabled_ui(
            !(busy || installed && install_only) && cfg!(windows),
            |ui| control(ui, label, true, 170.0),
        )
        .inner
        .on_hover_text("Install for this Windows account and update the selected applications")
        .clicked()
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        height: f32,
        busy: bool,
    ) -> Option<(usize, Targets)> {
        let width = ui.available_width();
        let mut apply = false;
        if width < 720.0 {
            if self.collection(ui, 132.0) {
                ui.separator();
                apply = self.details(ui, busy);
            }
        } else {
            let sidebar = (width * 0.25).clamp(210.0, 300.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 20.0;
                let mut matched = false;
                column(ui, sidebar, |ui| {
                    matched = self.collection(ui, (height - 115.0).max(132.0));
                });
                if matched {
                    column(ui, width - sidebar - 20.0, |ui| {
                        apply = self.details(ui, busy)
                    });
                }
            });
        }
        apply.then_some((self.selected, self.targets))
    }
}
