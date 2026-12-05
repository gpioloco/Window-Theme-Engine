use crate::palette::{mix, readable};
use crate::theme::{Appearance, Palette, Rgb};
use eframe::egui::*;

pub const CONTROL_HEIGHT: f32 = 32.0;

pub fn color([r, g, b]: Rgb) -> Color32 {
    Color32::from_rgb(r, g, b)
}
pub fn strong(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}
pub fn title(s: impl Into<String>, size: f32) -> RichText {
    RichText::new(s).font(strong(size))
}
pub fn small(s: impl Into<String>) -> RichText {
    RichText::new(s).monospace().size(12.0).weak()
}
pub fn muted(s: impl Into<String>) -> RichText {
    RichText::new(s).weak().size(13.0)
}
pub fn button(ui: &mut Ui, label: &str, primary: bool) -> Response {
    control(ui, label, primary, 108.0)
}

/// Buttons sharing a row use the same width and baseline.
pub fn control(ui: &mut Ui, label: &str, emphasized: bool, width: f32) -> Response {
    let v = ui.visuals();
    let (fill, ink, stroke) = if emphasized {
        (v.selection.bg_fill, v.selection.stroke.color, Stroke::NONE)
    } else {
        (
            v.window_fill,
            v.text_color(),
            v.widgets.noninteractive.bg_stroke,
        )
    };
    let response = ui
        .add_sized(
            [width, CONTROL_HEIGHT],
            Button::new(title(label, 14.0).color(ink))
                .fill(fill)
                .stroke(stroke)
                .corner_radius(4)
                .min_size(vec2(width, CONTROL_HEIGHT))
                .wrap_mode(TextWrapMode::Extend),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    if response.hovered() || response.has_focus() {
        ui.painter().rect_stroke(
            response.rect,
            4,
            Stroke::new(1.5_f32, ui.visuals().hyperlink_color),
            StrokeKind::Inside,
        );
    }
    response
}

/// Navigation and view choices use an underline, leaving filled buttons for actions.
pub fn tab(ui: &mut Ui, label: &str, selected: bool, width: f32) -> Response {
    let v = ui.visuals();
    let ink = if selected {
        v.text_color()
    } else {
        v.weak_text_color()
    };
    let response = ui
        .add(
            Button::new(RichText::new(label).size(14.0).color(ink))
                .selected(selected)
                .frame(false)
                .min_size(vec2(width, CONTROL_HEIGHT)),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    if selected || response.hovered() {
        let r = response.rect;
        let line = if selected {
            ui.visuals().hyperlink_color
        } else {
            ui.visuals().weak_text_color()
        };
        ui.painter().hline(
            r.left() + 4.0..=r.right() - 4.0,
            r.bottom() - 1.0,
            Stroke::new(1.5_f32, line),
        );
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect,
            4,
            Stroke::new(1.0_f32, ui.visuals().hyperlink_color),
            StrokeKind::Inside,
        );
    }
    response
}

pub fn setup(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "dm".into(),
        FontData::from_static(include_bytes!("../assets/fonts/DM-Sans-Regular.ttf")).into(),
    );
    fonts.font_data.insert(
        "dm-bold".into(),
        FontData::from_static(include_bytes!("../assets/fonts/DM-Sans-Semibold.ttf")).into(),
    );
    fonts
        .families
        .get_mut(&FontFamily::Proportional)
        .unwrap()
        .insert(0, "dm".into());
    let mut bold = fonts.families[&FontFamily::Proportional].clone();
    bold.insert(0, "dm-bold".into());
    fonts
        .families
        .insert(FontFamily::Name("semibold".into()), bold);
    ctx.set_fonts(fonts);
}

pub fn appearance(ctx: &Context, mode: Appearance, palette: &Palette) {
    let dark = mode == Appearance::Dark;
    let theme = if dark { Theme::Dark } else { Theme::Light };
    ctx.set_theme(theme);
    let mut style = (*ctx.style()).clone();
    let v = &mut style.visuals;
    *v = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let p = palette;
    let (base, raised, text, muted) = if dark {
        (24, 34, 235, 166)
    } else {
        (249, 239, 32, 93)
    };
    let background = mix([base; 3], p.background, 0.09);
    let surface = mix([raised; 3], p.surface, 0.10);
    let text = mix([text; 3], p.text, 0.08);
    let muted = mix([muted; 3], p.muted, 0.10);
    v.panel_fill = color(background);
    v.window_fill = color(surface);
    v.extreme_bg_color = color(background);
    v.override_text_color = Some(color(readable(text, surface)));
    v.weak_text_color = Some(color(readable(muted, surface)));
    v.hyperlink_color = color(readable(p.accent, background));
    v.selection.bg_fill = color(p.accent);
    v.selection.stroke = Stroke::new(1.0_f32, color(readable(text, p.accent)));
    let outline = Stroke::new(1.0_f32, color(mix(surface, text, 0.16)));
    v.window_stroke = outline;
    v.widgets.noninteractive.bg_stroke = outline;
    v.widgets.noninteractive.fg_stroke.color = v.text_color();
    for (widget, amount) in [
        (&mut v.widgets.inactive, 0.0),
        (&mut v.widgets.hovered, 0.08),
        (&mut v.widgets.active, 0.14),
    ] {
        let fill = mix(surface, p.accent, amount);
        widget.bg_fill = color(fill);
        widget.weak_bg_fill = color(fill);
        widget.bg_stroke = outline;
        widget.fg_stroke.color = color(readable(text, fill));
        widget.corner_radius = CornerRadius::same(4);
    }
    style.spacing.item_spacing = vec2(8.0, 8.0);
    style.spacing.interact_size.y = 24.0;
    style.spacing.button_padding = vec2(8.0, 4.0);
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(14.0));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(14.0));
    ctx.set_style_of(theme, style);
}

/// Three wallpaper proofs, drawn back to front. The fixed hit rectangle lets
/// the sheets separate under the pointer without moving its hover target.
pub fn wallpaper_mark(ui: &mut Ui) {
    let (r, response) = ui.allocate_exact_size(vec2(42.0, 36.0), Sense::hover());
    let lift = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered(), 0.16);
    let ground = ui.visuals().window_fill;
    let outline = ui.visuals().weak_text_color();
    let accent = ui.visuals().hyperlink_color;
    let p = ui.painter();
    for layer in 0..3 {
        let i = layer as f32;
        let center = r.center()
            + vec2(
                (i - 1.0) * (1.25 + 2.0 * lift),
                6.0 - i * (4.0 + 2.2 * lift),
            );
        let project = |u: f32, v: f32| center + vec2(12.5 * u + 6.2 * v, -4.8 * u + 6.0 * v);
        let top = layer == 2;
        let ink = if top { accent } else { outline };
        let corners = [
            (-0.94, -1.),
            (0.94, -1.),
            (1., -0.92),
            (1., 0.92),
            (0.94, 1.),
            (-0.94, 1.),
            (-1., 0.92),
            (-1., -0.92),
        ];
        let rim = corners.into_iter().map(|(u, v)| project(u, v)).collect();
        p.add(Shape::convex_polygon(
            rim,
            ground,
            Stroke::new(1.1_f32, ink),
        ));
        if top {
            p.add(Shape::line(
                vec![
                    project(-0.74, 0.6),
                    project(-0.18, -0.39),
                    project(0.1, 0.12),
                    project(0.32, -0.15),
                    project(0.74, 0.6),
                ],
                Stroke::new(1.0_f32, ink),
            ));
        }
    }
}

pub fn photo(p: &Painter, rect: Rect, texture: &TextureHandle, radius: CornerRadius) {
    let [w, h] = texture.size();
    let src = w as f32 / h as f32;
    let dest = rect.aspect_ratio();
    let extent = if src > dest {
        vec2(dest / src, 1.0)
    } else {
        vec2(1.0, src / dest)
    };
    let uv = Rect::from_center_size(pos2(0.5, 0.5), extent);
    p.add(epaint::RectShape::filled(rect, radius, Color32::WHITE).with_texture(texture.id(), uv));
}

pub fn editor_sample(p: &Painter, rect: Rect, t: &crate::theme::Theme) {
    let q = &t.palette;
    let ink = |source| color(crate::exovoid::ink(t.mode, source));
    let scale = (rect.width() / 630.0)
        .min((rect.height() - 32.0) / 139.0)
        .clamp(0.92, 1.65);
    let r = Rect::from_center_size(rect.center(), vec2(355.0, 139.0) * scale);
    p.rect_filled(
        r.translate(vec2(0.0, 5.0)),
        7,
        Color32::from_black_alpha(65),
    );
    p.rect_filled(r, 7, color(q.background));
    p.rect_stroke(
        r,
        7,
        Stroke::new(2.0_f32, color(t.focused.unwrap_or(q.accent))),
        StrokeKind::Inside,
    );
    let inner = r.shrink(2.0);
    p.rect_filled(
        Rect::from_min_size(inner.min, vec2(inner.width(), 27.0 * scale)),
        4,
        color(q.surface),
    );
    p.circle_filled(
        inner.min + vec2(13.0, 14.0) * scale,
        3.5 * scale,
        color(q.accent),
    );
    p.text(
        inner.min + vec2(23.0, 14.0) * scale,
        Align2::LEFT_CENTER,
        "palette.rs",
        FontId::monospace(11.0 * scale),
        ink(crate::exovoid::workbench("tab.activeForeground")),
    );
    let plain = crate::exovoid::workbench("editor.foreground");
    let function = crate::exovoid::syntax("entity.name.function");
    let lines: &[&[(&str, &str)]] = &[
        &[("// Desktop palette", crate::exovoid::syntax("comment"))],
        &[
            ("fn", crate::exovoid::syntax("keyword")),
            (" ", plain),
            ("main", function),
            ("() {", plain),
        ],
        &[
            ("    ", plain),
            ("apply", function),
            ("(", plain),
            ("\"theme\"", crate::exovoid::syntax("string")),
            (");", plain),
        ],
        &[("}", plain)],
    ];
    for (i, spans) in lines.iter().enumerate() {
        let y = inner.top() + (40.0 + 21.0 * i as f32) * scale;
        p.text(
            pos2(inner.left() + 14.0 * scale, y),
            Align2::LEFT_CENTER,
            (i + 1).to_string(),
            FontId::monospace(11.0 * scale),
            ink(crate::exovoid::workbench("editorLineNumber.foreground")),
        );
        let mut job = epaint::text::LayoutJob::default();
        for &(token, hex) in *spans {
            job.append(
                token,
                0.0,
                TextFormat::simple(FontId::monospace(13.0 * scale), ink(hex)),
            );
        }
        let line = p.layout_job(job);
        p.galley(
            pos2(inner.left() + 38.0 * scale, y - line.size().y / 2.0),
            line,
            Color32::WHITE,
        );
    }
}
