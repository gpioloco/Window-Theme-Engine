mod font_browser;
mod library_components;
use crate::{
    apply,
    design::*,
    palette,
    store::{Library, Store},
    theme::{Appearance, Effects, Palette, Photo, Theme, ThemeOption, Wallpaper, hex},
    wallpaper,
};
use anyhow::{Context as _, Result};
use eframe::egui::*;
use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    sync::mpsc::{self, Receiver},
};

#[derive(Clone, Copy, PartialEq, Hash)]
enum Page {
    Library,
    Editor,
    Components,
    Fonts,
}
#[derive(Clone, Copy, PartialEq)]
enum Filter {
    All,
    Presets,
    Custom,
}
struct Preview {
    source: Wallpaper,
    effects: Effects,
    texture: TextureHandle,
}
struct PhotoSample {
    thumbnail: image::RgbImage,
    palette: Option<Palette>,
}

impl PhotoSample {
    fn load(source: &Wallpaper) -> Result<Self> {
        let decoded = wallpaper::decode(source)?;
        let palette = palette::extract(&decoded);
        let rgb = wallpaper::opaque(decoded);
        let (w, h) = rgb.dimensions();
        let scale = (1000.0 / w.max(h) as f32).min(1.0);
        let thumbnail = image::imageops::thumbnail(
            &rgb,
            (w as f32 * scale).round().max(1.0) as u32,
            (h as f32 * scale).round().max(1.0) as u32,
        );
        Ok(Self { thumbnail, palette })
    }
}

#[derive(Default)]
struct Photos {
    bases: HashMap<Wallpaper, Result<PhotoSample, String>>,
    previews: HashMap<String, Preview>,
}
impl Photos {
    fn invalidate(&mut self, source: &Wallpaper) {
        self.bases.remove(source);
        self.previews.retain(|_, p| &p.source != source);
    }
    fn sample(&mut self, source: &Wallpaper) -> Result<&PhotoSample, String> {
        self.bases
            .entry(source.clone())
            .or_insert_with(|| PhotoSample::load(source).map_err(|e| format!("{e:#}")))
            .as_ref()
            .map_err(Clone::clone)
    }
    fn palette(&mut self, source: &Wallpaper) -> Result<Palette, String> {
        self.sample(source)?.palette.clone().ok_or_else(|| {
            "No visible colors found. Choose a wallpaper with visible pixels.".into()
        })
    }
    fn get(&mut self, ctx: &eframe::egui::Context, t: &Theme) -> Result<TextureHandle, String> {
        if let Some(p) = self.previews.get(&t.id)
            && p.source == t.wallpaper
            && p.effects == t.effects
        {
            return Ok(p.texture.clone());
        }
        let base = &self.sample(&t.wallpaper)?.thumbnail;
        let pixels = if t.effects == Effects::default() {
            rgb_image(base)
        } else {
            rgb_image(&wallpaper::render(base, t.effects))
        };
        let texture = ctx.load_texture(&t.id, pixels, TextureOptions::LINEAR);
        self.previews.insert(
            t.id.clone(),
            Preview {
                source: t.wallpaper.clone(),
                effects: t.effects,
                texture: texture.clone(),
            },
        );
        Ok(texture)
    }
}
fn rgb_image(image: &image::RgbImage) -> ColorImage {
    ColorImage::from_rgb(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    )
}

struct Draft {
    theme: Theme,
    original: Theme,
}
enum PickFor {
    NewTheme,
    Draft(String),
}
type PickResult = Result<Option<(PathBuf, PhotoSample)>>;

pub struct App {
    picker: rfd::FileDialog,
    confirm_restore: bool,
    delete_theme: Option<Theme>,
    component_edits: BTreeMap<ThemeOption, bool>,
    pending_photo: Option<(PickFor, Receiver<PickResult>)>,
    store: Store,
    library: Library,
    styled: Option<(Appearance, Palette)>,
    page: Page,
    filter: Filter,
    fonts: font_browser::FontBrowser,
    photos: Photos,
    draft: Option<Draft>,
    replace: Option<Theme>,
    show_code: bool,
    message: Option<(String, String)>,
    report: Option<(String, apply::Report)>,
    job: Option<(String, Receiver<Result<apply::Report>>)>,
}

impl App {
    pub fn new(store: Store, library: Library, picker: rfd::FileDialog) -> Self {
        Self {
            picker,
            pending_photo: None,
            confirm_restore: false,
            delete_theme: None,
            component_edits: BTreeMap::new(),
            store,
            library,
            styled: None,
            page: Page::Library,
            filter: Filter::All,
            fonts: Default::default(),
            photos: Photos::default(),
            draft: None,
            replace: None,
            show_code: false,
            message: None,
            report: None,
            job: None,
        }
    }
    fn themes(&self) -> Vec<Theme> {
        self.library.all().collect()
    }
    fn current(&self) -> Theme {
        self.library
            .all()
            .find(|t| t.id == self.library.selected)
            .unwrap_or_else(|| self.library.with_defaults(Theme::preset(Photo::Canopy)))
    }
    fn start_edit(&mut self, new: bool) {
        let mut theme = self.current();
        if new {
            theme = self.library.with_defaults(theme);
        }
        if new || !theme.id.starts_with("custom-") {
            theme.id = format!("custom-{}", crate::unique_id());
            theme.name = if new {
                "Untitled theme".into()
            } else {
                format!("{} copy", theme.name)
            };
        }
        self.request_edit(theme);
    }

    fn choose_wallpaper(&mut self, ctx: &eframe::egui::Context, target: PickFor) {
        if self.pending_photo.is_some() {
            return;
        }
        let dialog = self.picker.clone();
        let ctx = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.pending_photo = Some((target, rx));
        std::thread::spawn(move || {
            // On Windows rfd initializes this worker as a COM STA. The window's
            // thread continues pumping messages for the owned Explorer dialog.
            let result = dialog
                .pick_file()
                .map(|path| {
                    let sample = PhotoSample::load(&Wallpaper::Local(path.clone()))?;
                    Ok((path, sample))
                })
                .transpose();
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }

    fn finish_photo(&mut self) {
        let Some((_, rx)) = &self.pending_photo else {
            return;
        };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err(anyhow::anyhow!("Wallpaper selection was interrupted."))
            }
        };
        let (target, _) = self.pending_photo.take().unwrap();
        match result {
            Ok(Some((path, sample))) => {
                let source = Wallpaper::Local(path.clone());
                let palette = sample.palette.clone();
                self.photos.invalidate(&source);
                self.photos.bases.insert(source.clone(), Ok(sample));
                match target {
                    PickFor::NewTheme => match palette {
                        Some(palette) => self.request_edit(
                            self.library
                                .with_defaults(Theme::from_wallpaper(&path, palette)),
                        ),
                        None => {
                            self.message = Some((
                                "Could not create theme".into(),
                                "Choose a wallpaper with visible pixels.".into(),
                            ))
                        }
                    },
                    PickFor::Draft(id) => {
                        if let Some(draft) = &mut self.draft
                            && draft.theme.id == id
                        {
                            draft.theme.wallpaper = source;
                        }
                    }
                }
            }
            Ok(None) => {}
            Err(e) => self.message = Some(("Could not open wallpaper".into(), format!("{e:#}"))),
        }
    }

    fn request_edit(&mut self, theme: Theme) {
        if self.draft.as_ref().is_some_and(|d| d.theme != d.original) {
            self.replace = Some(theme);
        } else {
            self.edit(theme);
        }
    }
    fn edit(&mut self, t: Theme) {
        self.draft = Some(Draft {
            original: t.clone(),
            theme: t,
        });
        self.page = Page::Editor;
    }
    fn save(&mut self) -> Result<()> {
        let mut t = self
            .draft
            .as_ref()
            .context("Select a theme to edit")?
            .theme
            .clone();
        t.name = t.name.trim().into();
        t.code_theme = t.code_theme.trim().into();
        t.vim_scheme = t.vim_scheme.trim().into();
        t.validate()?;
        if let Wallpaper::Local(path) = &t.wallpaper {
            if path.parent() != Some(self.store.root.join("images").as_path()) {
                t.wallpaper = Wallpaper::Local(wallpaper::import(&self.store.root, &t.wallpaper)?);
            } else {
                wallpaper::decode(&t.wallpaper)?;
            }
        }
        let mut library = self.library.clone();
        if let Some(old) = library.themes.iter_mut().find(|old| old.id == t.id) {
            *old = t.clone();
        } else {
            library.themes.push(t.clone());
        }
        library.selected = t.id;
        self.store.save(&library)?;
        self.library = library;
        self.draft = None;
        self.page = Page::Library;
        self.filter = Filter::All;
        Ok(())
    }
    fn start_job(
        &mut self,
        ctx: &eframe::egui::Context,
        title: String,
        action: impl FnOnce(&std::path::Path) -> Result<apply::Report> + Send + 'static,
    ) {
        if self.job.is_some() {
            return;
        }
        let root = self.store.root.clone();
        let (tx, rx) = mpsc::channel();
        self.job = Some((title, rx));
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(action(&root));
            ctx.request_repaint();
        });
    }
    fn header(&mut self, ctx: &eframe::egui::Context, margin: i8) {
        let style = ctx.style();
        TopBottomPanel::top("masthead")
            .frame(
                Frame::new()
                    .fill(style.visuals.window_fill)
                    .inner_margin(Margin::symmetric(margin, 8)),
            )
            .show(ctx, |ui| {
                let narrow = ui.available_width() < 850.0;
                ui.horizontal(|ui| {
                    wallpaper_mark(ui);
                    ui.label(title("WTE", 20.0));
                    if ui.available_width() > 990.0 {
                        ui.label(muted("Window Theme Engine"));
                    }
                    if !narrow {
                        ui.add_space(12.0);
                        self.navigation(ui, 96.0);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, "New theme", false).clicked() {
                            self.start_edit(true);
                        }
                        let mode = self.library.app_mode;
                        if button(ui, &format!("App · {}", mode.label()), false)
                            .on_hover_text("Switch the app between light and dark")
                            .clicked()
                        {
                            self.library.app_mode = if mode == Appearance::Light {
                                Appearance::Dark
                            } else {
                                Appearance::Light
                            };
                            if let Err(e) = self.store.save(&self.library) {
                                self.library.app_mode = mode;
                                self.message =
                                    Some(("Could not save appearance".into(), format!("{e:#}")));
                            }
                        }
                    });
                });
                if narrow {
                    let width = (ui.available_width() - 3.0 * ui.spacing().item_spacing.x) / 4.0;
                    ui.horizontal(|ui| self.navigation(ui, width));
                }
            });
    }

    fn navigation(&mut self, ui: &mut Ui, width: f32) {
        for (page, label) in [
            (Page::Library, "Library"),
            (Page::Editor, "Theme editor"),
            (Page::Components, "Components"),
            (Page::Fonts, "Nerd Fonts"),
        ] {
            if tab(ui, label, self.page == page, width).clicked() {
                if page == Page::Editor && self.draft.is_none() {
                    self.start_edit(false);
                } else {
                    if page == Page::Fonts {
                        self.fonts.refresh();
                    }
                    self.page = page;
                }
            }
        }
    }

    fn library_ui(&mut self, ui: &mut Ui, height: f32) {
        let width = ui.available_width();
        if width < 760.0 {
            self.theme_list(ui, None);
            ui.separator();
            self.theme_workspace(ui, (width * 0.58).clamp(208.0, 360.0));
            return;
        }
        let sidebar = (width * 0.25).clamp(232.0, 300.0);
        let gap = 20.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let left = ui.cursor().min;
            ui.painter().vline(
                left.x + sidebar + gap * 0.5,
                left.y..=left.y + height,
                ui.visuals().window_stroke,
            );
            column(ui, sidebar, |ui| self.theme_list(ui, Some(height)));
            column(ui, width - sidebar - gap, |ui| {
                self.theme_workspace(ui, (height - 249.0).max(180.0));
            });
        });
    }

    fn theme_list(&mut self, ui: &mut Ui, height: Option<f32>) {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        let top = ui.cursor().top();
        ui.horizontal(|ui| {
            ui.label(title("Theme library", 24.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(small(format!("{} themes", self.library.all().count())))
                    .on_hover_text("Themes in the library");
            });
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (filter, label, width) in [
                (Filter::All, "All themes", 76.0),
                (Filter::Presets, "Presets", 64.0),
                (Filter::Custom, "Custom", 64.0),
            ] {
                if tab(ui, label, self.filter == filter, width).clicked() {
                    self.filter = filter;
                }
            }
        });
        if !self.library.hidden_presets.is_empty() && ui.link("Restore bundled presets").clicked() {
            let mut library = self.library.clone();
            library.hidden_presets.clear();
            if library.selected.is_empty() {
                library.selected = "canopy".into();
            }
            match self.store.save(&library) {
                Ok(()) => {
                    self.library = library;
                    self.filter = Filter::All;
                }
                Err(e) => {
                    self.message = Some(("Could not restore presets".into(), format!("{e:#}")))
                }
            }
        }
        let list_height =
            height.map_or(168.0, |h| (h - (ui.cursor().top() - top) - 96.0).max(168.0));
        ScrollArea::vertical()
            .id_salt("theme-collection")
            .max_height(list_height)
            .min_scrolled_height(list_height)
            .auto_shrink([false, height.is_none()])
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 4.0;
                let mut empty = true;
                for t in self.themes() {
                    let custom = t.id.starts_with("custom-");
                    if (self.filter == Filter::Presets && custom)
                        || (self.filter == Filter::Custom && !custom)
                    {
                        continue;
                    }
                    empty = false;
                    let active = t.id == self.library.selected;
                    let (r, response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
                    response.widget_info(|| {
                        WidgetInfo::selected(WidgetType::SelectableLabel, true, active, &t.name)
                    });
                    if active || response.hovered() {
                        ui.painter().rect_filled(
                            r,
                            4,
                            if active {
                                ui.visuals().window_fill
                            } else {
                                ui.visuals().widgets.hovered.weak_bg_fill
                            },
                        );
                    }
                    if active {
                        ui.painter().rect_filled(
                            Rect::from_min_size(r.min + vec2(0.0, 8.0), vec2(3.0, 36.0)),
                            1,
                            ui.visuals().hyperlink_color,
                        );
                    }
                    ui.painter()
                        .hline(r.x_range(), r.bottom(), ui.visuals().window_stroke);
                    let thumb = Rect::from_min_size(r.min + vec2(12.0, 8.0), vec2(52.0, 36.0));
                    self.preview(ui, thumb, &t, CornerRadius::same(3), false);
                    let text = Rect::from_min_max(
                        pos2(thumb.right() + 12.0, r.top() + 5.0),
                        r.max - vec2(8.0, 3.0),
                    );
                    let mut labels =
                        ui.new_child(UiBuilder::new().max_rect(text).sense(Sense::hover()));
                    labels.spacing_mut().item_spacing.y = 1.0;
                    labels.add(
                        Label::new(title(&t.name, 15.0))
                            .truncate()
                            .selectable(false),
                    );
                    labels.add(Label::new(muted(theme_kind(&t)).size(12.0)).selectable(false));
                    if response.has_focus() {
                        ui.painter().rect_stroke(
                            r,
                            4,
                            Stroke::new(1.0_f32, ui.visuals().hyperlink_color),
                            StrokeKind::Inside,
                        );
                    }
                    if response
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(&t.name)
                        .clicked()
                        && !active
                    {
                        self.library.selected = t.id.clone();
                        if let Err(e) = self.store.save(&self.library) {
                            self.message =
                                Some(("Could not save theme selection".into(), format!("{e:#}")));
                        }
                    }
                }
                if empty {
                    ui.label(muted(if self.filter == Filter::Custom {
                        "No custom themes yet"
                    } else {
                        "No themes in this collection"
                    }));
                    if button(ui, "Create a theme", false).clicked() {
                        self.start_edit(true);
                    }
                }
            });
        ui.separator();
        let mut actions = |ui: &mut Ui, width| {
            if control(ui, "Theme from wallpaper…", false, width)
                .on_hover_text("Create a theme from a wallpaper")
                .clicked()
            {
                self.choose_wallpaper(ui.ctx(), PickFor::NewTheme);
            }
            ui.add_enabled_ui(self.job.is_none(), |ui| {
                if control(ui, "Restore", false, width)
                    .on_hover_text("Restore settings from before WTE applied a theme")
                    .clicked()
                {
                    self.confirm_restore = true;
                }
            });
        };
        if height.is_none() {
            let width = (ui.available_width() - ui.spacing().item_spacing.x) * 0.5;
            ui.horizontal(|ui| actions(ui, width));
        } else {
            actions(ui, ui.available_width());
        }
    }

    fn theme_workspace(&mut self, ui: &mut Ui, photo_height: f32) {
        if self.library.all().next().is_none() {
            ui.label(title("Your theme library is empty", 24.0));
            ui.label(muted(
                "Create a theme from a wallpaper or restore the bundled presets.",
            ));
            return;
        }
        let selected = self.current();
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        ui.horizontal(|ui| {
            let width = ui.available_width();
            let actions_width = 216.0 + ui.spacing().item_spacing.x;
            column(
                ui,
                width - actions_width - ui.spacing().item_spacing.x,
                |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.add(Label::new(title(&selected.name, 28.0)).truncate())
                        .on_hover_text(&selected.name);
                    ui.label(muted(theme_kind(&selected)));
                },
            );
            let label = if self.job.is_some() {
                "Working…"
            } else {
                "Apply theme"
            };
            if button(ui, "Edit theme", false).clicked() {
                self.start_edit(false);
            }
            let apply = ui
                .add_enabled_ui(self.job.is_none(), |ui| button(ui, label, true))
                .inner;
            let apply = if selected.vscode && selected.code_theme.trim().is_empty() {
                apply.on_hover_text(format!(
                    "VS Code uses {}. On first use WTE installs the bundled theme through VS Code.",
                    crate::exovoid::name(selected.mode)
                ))
            } else {
                apply
            };
            if apply.clicked() {
                let t = selected.clone();
                self.start_job(
                    ui.ctx(),
                    format!("Apply results · {}", t.name),
                    move |root| apply::run(root, &t),
                );
            }
        });
        self.workspace_preview(ui, &selected, photo_height);
        palette_readout(ui, &selected);
        let components = [
            (selected.desktop, "Windows"),
            (selected.desktop && selected.pointers, "Pointers"),
            (selected.vscode, "VS Code"),
            (selected.nvim, "Neovim"),
            (selected.glaze, "GlazeWM"),
            (selected.rillshift, "Rillshift"),
            (selected.clogger, "Clogger"),
            (selected.terminal || selected.terminal_fit, "Terminal"),
            (selected.posh, "Oh My Posh"),
            (selected.chrome, "Chrome"),
            (selected.firefox, "Firefox"),
        ]
        .into_iter()
        .filter_map(|(on, name)| on.then_some(name))
        .collect::<Vec<_>>()
        .join(" · ");
        ui.separator();
        ui.horizontal(|ui| {
            let width = ui.available_width() - 115.0 - ui.spacing().item_spacing.x;
            column(ui, width, |ui| {
                ui.label(muted(format!("Applies to   {components}")));
            });
            if ui
                .add_enabled_ui(self.job.is_none(), |ui| {
                    control(ui, "Delete theme…", false, 115.0)
                })
                .inner
                .on_hover_text("Remove this theme from the library")
                .clicked()
            {
                self.delete_theme = Some(selected);
            }
        });
    }

    fn preview(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        t: &Theme,
        radius: CornerRadius,
        full_preview: bool,
    ) {
        match self.photos.get(ui.ctx(), t) {
            Ok(texture) => {
                photo(ui.painter(), rect, &texture, radius);
                if full_preview && t.mouse_glow {
                    mouse_glow_preview(ui, rect, t);
                }
            }
            Err(error) => {
                ui.painter().rect_filled(
                    rect,
                    radius,
                    ui.visuals().widgets.noninteractive.bg_stroke.color,
                );
                if full_preview {
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        "Wallpaper unavailable",
                        FontId::proportional(15.0),
                        ui.visuals().text_color(),
                    );
                }
                ui.interact(rect, ui.id().with((&t.id, "error")), Sense::hover())
                    .on_hover_text(error);
            }
        }
        if full_preview && self.show_code {
            editor_sample(ui.painter(), rect, t);
        }
    }

    fn workspace_preview(&mut self, ui: &mut Ui, t: &Theme, height: f32) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        self.preview(ui, r, t, CornerRadius::same(3), true);
        ui.painter()
            .rect_stroke(r, 3, ui.visuals().window_stroke, StrokeKind::Inside);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (code, name, width) in [(false, "Wallpaper", 80.0), (true, "Editor", 56.0)] {
                if tab(ui, name, self.show_code == code, width).clicked() {
                    self.show_code = code;
                }
            }
            let credit = match &t.wallpaper {
                Wallpaper::Bundled(p) => format!("Photo by {}", p.credit()),
                Wallpaper::Local(_) => String::from("Custom wallpaper"),
            };
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add(Label::new(muted(&credit).size(12.0)).truncate())
                    .on_hover_text(credit);
            });
        });
    }
    fn editor_ui(&mut self, ui: &mut Ui, height: f32) {
        let Some(mut draft) = self.draft.take() else {
            self.page = Page::Library;
            return;
        };
        let t = &mut draft.theme;
        let mut save = false;
        page_heading(ui, "Theme editor", |ui| {
            save = button(ui, "Save theme", true).clicked();
        });
        let width = ui.available_width();
        let gap = 20.0;
        let body_height = (height - 56.0).max(264.0);
        if width < 760.0 {
            self.workspace_preview(ui, t, (width * 0.56).clamp(208.0, 340.0));
            self.editor_settings(ui, t);
            components_section(ui, t);
        } else {
            let wide = width >= 1320.0;
            let settings = (width * 0.235).clamp(276.0, 360.0);
            let components = if wide {
                (width * 0.22).clamp(284.0, 376.0)
            } else {
                0.0
            };
            let preview = width - settings - gap - if wide { components + gap } else { 0.0 };
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                column(ui, settings, |ui| {
                    inspector(ui, "theme-settings", body_height, |ui| {
                        self.editor_settings(ui, t);
                        if !wide {
                            components_section(ui, t);
                        }
                    });
                });
                column(ui, preview, |ui| {
                    let caption_height = if preview < 480.0 { 164.0 } else { 104.0 };
                    self.workspace_preview(ui, t, (body_height - caption_height).max(180.0));
                    palette_readout(ui, t);
                });
                if wide {
                    column(ui, components, |ui| {
                        inspector(ui, "component-settings", body_height, |ui| {
                            components_section(ui, t)
                        });
                    });
                }
            });
        }
        self.draft = Some(draft);
        if save && let Err(e) = self.save() {
            self.message = Some(("Could not save theme".into(), format!("{e:#}")));
        }
    }
    fn editor_settings(&mut self, ui: &mut Ui, t: &mut Theme) {
        name_section(ui, t);
        self.wallpaper_section(ui, t);
        effects_section(ui, t);
        self.palette_section(ui, t);
    }

    fn wallpaper_section(&mut self, ui: &mut Ui, t: &mut Theme) {
        section(ui, "Wallpaper", |ui| {
            let selected = match &t.wallpaper {
                Wallpaper::Bundled(p) => p.title().to_owned(),
                Wallpaper::Local(p) => p
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
            };
            ui.spacing_mut().interact_size.y = CONTROL_HEIGHT;
            ComboBox::from_id_salt("wallpicker")
                .selected_text(selected)
                .width(ui.available_width())
                .truncate()
                .show_ui(ui, |ui| {
                    for p in Photo::ALL {
                        ui.selectable_value(&mut t.wallpaper, Wallpaper::Bundled(p), p.title());
                    }
                });
            if control(ui, "Choose local image…", false, ui.available_width()).clicked() {
                self.choose_wallpaper(ui.ctx(), PickFor::Draft(t.id.clone()));
            }
        });
    }
    fn palette_section(&mut self, ui: &mut Ui, t: &mut Theme) {
        section(ui, "Color palette", |ui| {
            ui.horizontal(|ui| {
                ui.label("Theme mode");
                let mut mode = t.mode;
                let width = (ui.available_width() - ui.spacing().item_spacing.x) * 0.5;
                for value in [Appearance::Light, Appearance::Dark] {
                    if tab(ui, value.label(), mode == value, width).clicked() {
                        mode = value;
                    }
                }
                t.set_mode(mode);
            });
            let p = &mut t.palette;
            ui.columns(2, |cols| {
                for (i, (label, value)) in [
                    ("Background", &mut p.background),
                    ("Surface", &mut p.surface),
                    ("Text", &mut p.text),
                    ("Muted", &mut p.muted),
                    ("Accent", &mut p.accent),
                    ("Secondary", &mut p.secondary),
                ]
                .into_iter()
                .enumerate()
                {
                    cols[i % 2].horizontal(|ui| {
                        ui.color_edit_button_srgb(value).on_hover_text(hex(*value));
                        ui.label(label);
                    });
                }
            });
            if control(ui, "Use wallpaper colors", false, ui.available_width()).clicked() {
                match self.photos.palette(&t.wallpaper) {
                    Ok(palette) => t.use_wallpaper_colors(palette),
                    Err(detail) => {
                        self.message = Some(("Could not detect wallpaper colors".into(), detail))
                    }
                }
            }
        });
    }
    fn dialogs(&mut self, ctx: &eframe::egui::Context) {
        if let Some((name, rx)) = &self.job {
            match rx.try_recv() {
                Ok(Ok(report)) => {
                    self.fonts.refresh();
                    self.report = Some((name.clone(), report));
                    self.job = None;
                }
                Ok(Err(e)) => {
                    self.message = Some((name.clone(), format!("{e:#}")));
                    self.job = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.message = Some((
                        name.clone(),
                        "The operation was interrupted. Check the component settings before retrying.".into(),
                    ));
                    self.job = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(theme) = self.delete_theme.clone() {
            let modal = Modal::new(Id::new("delete-theme")).show(ctx, |ui| {
                ui.set_width(360.0);
                ui.label(title("Delete theme?", 22.0));
                ui.label(format!("Remove “{}” from your library? Your current desktop and wallpaper files are kept.", theme.name));
                if self.draft.as_ref().is_some_and(|d| d.theme.id == theme.id && d.theme != d.original) {
                    ui.label("Unsaved edits to this theme will also be discarded.");
                }
                if !theme.id.starts_with("custom-") { ui.label(muted("You can restore bundled presets from the library.")); }
                ui.horizontal(|ui| {
                    if button(ui, "Cancel", false).clicked() { self.delete_theme = None; }
                    if button(ui, "Delete theme", true).clicked() {
                        let mut library = self.library.clone();
                        match library.delete(&theme.id).and_then(|()| self.store.save(&library)) {
                            Ok(()) => {
                                self.library = library;
                                self.photos.previews.remove(&theme.id);
                                if self.draft.as_ref().is_some_and(|d| d.theme.id == theme.id) { self.draft = None; }
                                self.filter = Filter::All;
                            },
                            Err(e) => self.message = Some(("Could not delete theme".into(), format!("{e:#}"))),
                        }
                        self.delete_theme = None;
                    }
                });
            });
            if modal.should_close() {
                self.delete_theme = None;
            }
            return;
        }
        if self.confirm_restore {
            let modal = Modal::new(Id::new("restore-confirm")).show(ctx, |ui| {
                ui.set_width(410.0);
                ui.label(title("Restore previous settings?", 22.0));
                ui.label("Restore each component to the state saved before its first change. WTE backs up files it replaces during restore. Your theme library stays available.");
                ui.horizontal(|ui| {
                    if control(ui, "Cancel", false, 145.0).clicked() { self.confirm_restore = false; }
                    if control(ui, "Restore settings", true, 145.0).clicked() {
                        self.confirm_restore = false;
                        self.start_job(ctx, "Restore results".into(), apply::restore);
                    }
                });
            });
            if modal.should_close() {
                self.confirm_restore = false;
            }
            return;
        }
        if let Some((label, detail)) = &self.message {
            let close = Modal::new(Id::new("message")).show(ctx, |ui| {
                ui.set_width(420.0);
                ui.label(title(label, 22.0));
                ui.label(detail);
                button(ui, "Close", true).clicked()
            });
            if close.inner || close.should_close() {
                self.message = None;
            }
        } else if let Some((name, report)) = &self.report {
            let close = Modal::new(Id::new("report")).show(ctx, |ui| {
                ui.set_width((ctx.content_rect().width() - 48.0).min(470.0));
                ui.label(title(name, 22.0));
                ScrollArea::vertical()
                    .max_height((ctx.content_rect().height() - 160.0).max(100.0))
                    .show(ui, |ui| {
                        for entry in &report.entries {
                            ui.separator();
                            ui.label(title(entry.component, 15.0));
                            ui.colored_label(
                                if entry.error {
                                    ui.visuals().error_fg_color
                                } else {
                                    ui.visuals().weak_text_color()
                                },
                                &entry.detail,
                            );
                            if let Some(path) = &entry.path {
                                ui.label(small(path.display().to_string()));
                                if button(ui, "Copy path", false).clicked() {
                                    ui.ctx().copy_text(path.to_string_lossy().into_owned());
                                }
                            }
                        }
                    });
                button(ui, "Done", true).clicked()
            });
            if close.inner || close.should_close() {
                self.report = None;
            }
        } else if self.replace.is_some() {
            let modal = Modal::new(Id::new("replace-draft")).show(ctx, |ui| {
                ui.set_width(350.0);
                ui.label(title("Replace unsaved edits?", 21.0));
                ui.horizontal(|ui| {
                    if button(ui, "Keep editing", false).clicked() {
                        self.replace = None;
                        self.page = Page::Editor;
                    }
                    if button(ui, "Discard edits", true).clicked()
                        && let Some(t) = self.replace.take()
                    {
                        self.edit(t);
                    }
                });
            });
            if modal.should_close() {
                self.replace = None;
            }
        }
    }
}

fn theme_kind(t: &Theme) -> String {
    let source = if t.id.starts_with("custom-") {
        "Custom"
    } else {
        "Preset"
    };
    format!("{source} · {}", t.mode.label())
}

fn palette_readout(ui: &mut Ui, t: &Theme) {
    let colors = t.palette.colors();
    let roles = [
        "Background",
        "Surface",
        "Muted",
        "Accent",
        "Secondary",
        "Text",
    ];
    let columns = if ui.available_width() < 480.0 { 3 } else { 6 };
    for row in (0..6).step_by(columns) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
        let w = r.width() / columns as f32;
        for col in 0..columns {
            let i = row + col;
            let left = r.left() + col as f32 * w;
            let origin = pos2(left, r.top());
            ui.painter().rect_filled(
                Rect::from_min_size(origin, vec2(w, 16.0)),
                0,
                color(colors[i]),
            );
            let label_rect = Rect::from_min_size(origin + vec2(0.0, 19.0), vec2(w, 36.0));
            let mut labels = ui.new_child(UiBuilder::new().max_rect(label_rect));
            labels.spacing_mut().item_spacing.y = 1.0;
            labels.add(Label::new(RichText::new(roles[i]).size(12.0)).truncate());
            labels.add(Label::new(small(hex(colors[i])).size(11.0)).truncate());
        }
    }
}

fn page_heading(ui: &mut Ui, name: &str, actions: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.label(title(name, 24.0));
        ui.with_layout(Layout::right_to_left(Align::Center), actions);
    });
    ui.add_space(4.0);
}

fn column(ui: &mut Ui, width: f32, body: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        body(ui);
    });
}

fn inspector(ui: &mut Ui, id: &str, height: f32, body: impl FnOnce(&mut Ui)) {
    ScrollArea::vertical()
        .id_salt(id)
        .max_height(height)
        .min_scrolled_height(height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            body(ui);
        });
}
fn name_section(ui: &mut Ui, t: &mut Theme) {
    section(ui, "Theme name", |ui| {
        ui.add(
            TextEdit::singleline(&mut t.name)
                .background_color(ui.visuals().panel_fill)
                .margin(Margin::symmetric(8, 6))
                .desired_width(f32::INFINITY)
                .char_limit(64)
                .hint_text("Theme name"),
        );
    });
}
fn effects_section(ui: &mut Ui, t: &mut Theme) {
    section(ui, "Wallpaper effects", |ui| {
        effect(ui, "Blur", &mut t.effects.blur);
        effect(ui, "Raindrops", &mut t.effects.rain);
        effect(ui, "Film grain", &mut t.effects.grain);
        ui.checkbox(&mut t.mouse_glow, "Mouse glow");
        if t.mouse_glow {
            let g = &mut t.glow;
            ui.horizontal(|ui| {
                ui.label("Glow color");
                ui.color_edit_button_srgb(&mut g.color);
                ui.label(small(hex(g.color)));
            });
            ui.label("Radius");
            ui.add(Slider::new(&mut g.radius, 1..=512).suffix(" px"));
            effect(ui, "Softness", &mut g.softness);
            effect(ui, "Opacity", &mut g.opacity);
            ui.label("Follow delay");
            ui.add(Slider::new(&mut g.follow_ms, 0..=1000).suffix(" ms"))
                .on_hover_text(
                    "Zero follows the pointer immediately. Higher values ease toward it.",
                );
            ui.label(muted("Hover over the wallpaper to preview. Apply the theme to use the glow on your desktop."));
        }
    });
}
fn mouse_glow_preview(ui: &Ui, rect: Rect, theme: &Theme) {
    let id = ui.id().with(("mouse-glow-position", &theme.id));
    let Some(target) = ui
        .ctx()
        .pointer_hover_pos()
        .filter(|_| ui.rect_contains_pointer(rect))
    else {
        ui.ctx().data_mut(|d| d.remove::<Pos2>(id));
        return;
    };
    let glow = theme.glow;
    let old = ui.ctx().data(|d| d.get_temp::<Pos2>(id)).unwrap_or(target);
    let [x, y] = glow.follow(
        [old.x, old.y],
        [target.x, target.y],
        ui.input(|i| i.stable_dt),
    );
    let center = pos2(x, y);
    ui.ctx().data_mut(|d| d.insert_temp(id, center));
    if center.distance(target) > 0.25 {
        ui.ctx().request_repaint();
    }

    // Cache one mask; color, opacity, position and radius only change the draw call.
    let texture_id = Id::new("mouse-glow-mask");
    let cached = ui
        .ctx()
        .data(|d| d.get_temp::<(u8, TextureHandle)>(texture_id));
    let texture = if let Some((_, texture)) = cached.filter(|(s, _)| *s == glow.softness) {
        texture
    } else {
        const SIDE: usize = 256;
        let mask = crate::glow::Glow {
            opacity: 100,
            ..glow
        };
        let pixels = (0..SIDE * SIDE)
            .map(|i| {
                let unit = |n: usize| (n as f32 + 0.5) * (2.0 / SIDE as f32) - 1.0;
                Color32::from_white_alpha(mask.alpha(unit(i % SIDE).hypot(unit(i / SIDE))))
            })
            .collect();
        let texture = ui.ctx().load_texture(
            "Mouse glow",
            ColorImage::new([SIDE, SIDE], pixels),
            TextureOptions::LINEAR,
        );
        ui.ctx()
            .data_mut(|d| d.insert_temp(texture_id, (glow.softness, texture.clone())));
        texture
    };
    let diameter = 2.0 * f32::from(glow.radius) / ui.ctx().pixels_per_point();
    let [r, g, b] = glow.color;
    ui.painter()
        .with_clip_rect(rect.intersect(ui.clip_rect()))
        .image(
            texture.id(),
            Rect::from_center_size(center, Vec2::splat(diameter)),
            Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
            Color32::from_rgba_unmultiplied(r, g, b, glow.alpha(0.0)),
        );
}

fn pointer_preview(ui: &mut Ui, accent: crate::theme::Rgb) {
    use crate::pointers::{ROLES, render};
    let id = ui.id().with("frosted-pointer-texture");
    let cached = ui
        .ctx()
        .data(|data| data.get_temp::<(crate::theme::Rgb, TextureHandle)>(id));
    let texture = if let Some((_, texture)) = cached.filter(|(rgb, _)| *rgb == accent) {
        texture
    } else {
        let mut strip = image::RgbaImage::new(4 * 64, 64);
        for (i, key) in ["Arrow", "Hand", "IBeam", "Wait"].iter().enumerate() {
            let role = ROLES.iter().position(|r| r.key == *key).unwrap();
            image::imageops::replace(&mut strip, &render(role, 64, accent), i as i64 * 64, 0);
        }
        let image = ColorImage::from_rgba_unmultiplied([256, 64], strip.as_raw());
        let texture =
            ui.ctx()
                .load_texture("Frosted glass pointers", image, TextureOptions::LINEAR);
        ui.ctx()
            .data_mut(|data| data.insert_temp(id, (accent, texture.clone())));
        texture
    };
    let (r, response) = ui.allocate_exact_size(vec2(144.0, 40.0), Sense::hover());
    let (light, dark) = r.split_left_right_at_fraction(0.5);
    ui.painter().rect_filled(light, 3, Color32::from_gray(228));
    ui.painter().rect_filled(dark, 3, Color32::from_gray(45));
    ui.painter().image(
        texture.id(),
        r.shrink2(vec2(8.0, 4.0)),
        Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    response.on_hover_text("Normal select, link, text and busy pointers");
}

fn components_section(ui: &mut Ui, t: &mut Theme) {
    section(ui, "Components", |ui| {
        ui.checkbox(&mut t.desktop, "Windows wallpaper, accent and mode");
        if t.desktop {
            ui.indent("windows-pointers", |ui| {
                ui.checkbox(&mut t.pointers, "Frosted glass pointers")
                    .on_hover_text("Color the Windows pointer set with this theme’s accent");
                if t.pointers {
                    pointer_preview(ui, t.palette.accent);
                }
            });
        }
        ui.checkbox(&mut t.vscode, "Visual Studio Code");
        if t.vscode {
            ui.add(TextEdit::singleline(&mut t.code_theme).background_color(ui.visuals().panel_fill).margin(Margin::symmetric(8,6)).hint_text("ExoVoid, or installed VS Code theme").desired_width(f32::INFINITY)).on_hover_text("Leave blank to use ExoVoid syntax with your palette. WTE installs the bundled ExoVoid theme through VS Code on first use.");
        }
        if t.vscode && t.code_theme.trim().is_empty() {
            ui.label(muted(
                "First use installs the bundled ExoVoid theme in VS Code if needed.",
            ));
        }
        ui.checkbox(&mut t.nvim, "Neovim");
        if t.nvim {
            ui.add(
                TextEdit::singleline(&mut t.vim_scheme)
                    .background_color(ui.visuals().panel_fill)
                    .margin(Margin::symmetric(8, 6))
                    .hint_text("ExoVoid syntax, or installed colorscheme")
                    .desired_width(f32::INFINITY),
            )
            .on_hover_text("Leave blank to use matching ExoVoid syntax with your palette.");
        }
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut t.chrome, "Chrome");
            ui.checkbox(&mut t.firefox, "Firefox");
        });
        if t.chrome {
            ui.label(muted("Load the Chrome folder once. Fully exit and reopen Chrome after switching palettes."))
                .on_hover_text("For live Windows accent changes, use Chrome’s default theme and enable Follow device colors in Chrome’s Appearance settings.");
        }
        if t.firefox {
            ui.label(muted(
                "Load the exported theme in Firefox using the path in Apply results.",
            ));
        }
        ui.checkbox(&mut t.clogger, "Clogger colors and mode");
        ui.checkbox(&mut t.terminal, "Windows Terminal colors");
        ui.checkbox(&mut t.terminal_fit, "Fit terminal to tiled windows")
                    .on_hover_text("Align inherited font metrics with the startup profile, remove padding, hide the scrollbar and allow smooth resizing. Restore recovers your original settings.");
        ui.checkbox(&mut t.posh, "Oh My Posh prompt");
        if t.posh {
            ui.label(muted("Point your shell’s Oh My Posh configuration at the exported file once. Apply results includes the path."));
        }
        ui.checkbox(&mut t.glaze, "GlazeWM border colors");
        ui.checkbox(&mut t.rillshift, "Rillshift borders and bar accent");
        if t.glaze || t.rillshift {
            border_picker(ui, "Focused", t.palette.accent, &mut t.focused);
            border_picker(ui, "Unfocused", t.palette.surface, &mut t.unfocused);
        }
    });
}
fn section(ui: &mut Ui, name: &str, body: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.label(title(name, 16.0));
        let r = ui.available_rect_before_wrap();
        ui.painter().hline(
            r.x_range(),
            ui.min_rect().center().y,
            ui.visuals().window_stroke,
        );
    });
    body(ui);
    ui.add_space(8.0);
}
fn effect(ui: &mut Ui, label: &str, value: &mut u8) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            vec2(76.0, 24.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_width(76.0);
                ui.label(label);
            },
        );
        ui.spacing_mut().slider_width = (ui.available_width() - 61.0).max(40.0);
        ui.add(Slider::new(value, 0..=100).suffix("%"))
            .on_hover_text(label);
    });
}
fn border_picker(
    ui: &mut Ui,
    label: &str,
    base: crate::theme::Rgb,
    value: &mut Option<crate::theme::Rgb>,
) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            vec2(68.0, 24.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_width(68.0);
                ui.label(muted(label));
            },
        );
        let mut linked = value.is_none();
        if ui.checkbox(&mut linked, "Use palette").changed() {
            *value = if linked { None } else { Some(base) };
        }
        if let Some(rgb) = value {
            ui.color_edit_button_srgb(rgb);
        } else {
            ui.label(small(hex(base)));
        }
    });
}

impl eframe::App for App {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Keep the library lock until an in-flight apply or restore finishes.
        if let Some((_, job)) = self.job.take() {
            let _ = job.recv();
        }
    }

    fn update(&mut self, ctx: &eframe::egui::Context, _frame: &mut eframe::Frame) {
        self.finish_photo();
        let theme = match (&self.page, &self.draft) {
            (Page::Editor, Some(draft)) => &draft.theme,
            _ => &self.current(),
        };
        let mode = self.library.app_mode;
        let palette = if theme.mode == mode {
            theme.palette.clone()
        } else {
            theme.palette.variant(mode)
        };
        if self
            .styled
            .as_ref()
            .is_none_or(|(old, p)| *old != mode || p != &palette)
        {
            if self.styled.as_ref().is_none_or(|(old, _)| *old != mode) {
                ctx.send_viewport_cmd(ViewportCommand::SetTheme(if mode == Appearance::Dark {
                    SystemTheme::Dark
                } else {
                    SystemTheme::Light
                }));
            }
            appearance(ctx, mode, &palette);
            self.styled = Some((mode, palette.clone()));
        }
        let margin = if ctx.content_rect().width() < 750.0 {
            16
        } else if ctx.content_rect().width() > 1450.0 {
            28
        } else {
            24
        };
        self.header(ctx, margin);
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(Margin::symmetric(margin, 16)),
            )
            .show(ctx, |ui| {
                let height = ui.available_height();
                ScrollArea::vertical()
                    .id_salt(self.page)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        match self.page {
                            Page::Library => self.library_ui(ui, height),
                            Page::Editor => self.editor_ui(ui, height),
                            Page::Components => self.library_components(ui),
                            Page::Fonts => {
                                if let Some((index, targets)) =
                                    self.fonts.show(ui, height, self.job.is_some())
                                {
                                    let font = &crate::fonts::CATALOG[index];
                                    self.start_job(
                                        ui.ctx(),
                                        format!("{} · Font results", font.label),
                                        move |root| crate::fonts::apply(root, font, targets),
                                    );
                                }
                            }
                        }
                    });
            });
        if self.pending_photo.is_some() {
            Modal::new(Id::new("opening-wallpaper")).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Opening wallpaper…");
                });
            });
        } else {
            self.dialogs(ctx);
        }
    }
}
