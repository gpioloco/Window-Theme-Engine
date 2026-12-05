use super::*;

impl App {
    pub(super) fn library_components(&mut self, ui: &mut Ui) {
        let themes = self.themes();
        let mut save = false;
        page_heading(ui, "Library components", |ui| {
            save = ui
                .add_enabled_ui(!self.component_edits.is_empty(), |ui| {
                    control(ui, "Apply to all themes", true, 153.0)
                })
                .inner
                .clicked();
        });
        ui.label(muted("Choose On or Off to update a component in every saved theme and set the default for new themes."));
        ui.add_space(8.0);
        let width = ui.available_width();
        let visible = themes
            .len()
            .min(((width - 468.0) / 100.0).clamp(0.0, 6.0) as usize);
        let gap = 8.0;
        let controls_width = 148.0;
        let count_width = 62.0;
        let available = width - controls_width - count_width - gap * (visible + 2) as f32;
        let name_width = if visible == 0 {
            available
        } else {
            (available * 0.4).max(180.0)
        };
        let theme_width = (available - name_width) / visible.max(1) as f32;
        ui.spacing_mut().item_spacing = vec2(gap, 3.0);
        let cell = |ui: &mut Ui, width, label: RichText| {
            ui.allocate_ui_with_layout(
                vec2(width, CONTROL_HEIGHT),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_width(width);
                    ui.add(Label::new(label).truncate())
                },
            )
            .inner
        };
        ui.horizontal(|ui| {
            cell(ui, name_width, muted("Component"));
            for t in &themes[..visible] {
                cell(ui, theme_width, muted(&t.name)).on_hover_text(&t.name);
            }
            cell(ui, count_width, muted("Enabled"));
            cell(ui, controls_width, muted("Change"));
        });
        for &option in ThemeOption::ALL {
            let count = themes.iter().filter(|t| option.enabled(t)).count();
            let line = ui.cursor().min;
            ui.painter()
                .hline(line.x..=line.x + width, line.y, ui.visuals().window_stroke);
            ui.push_id(option, |ui| {
                ui.horizontal(|ui| {
                    cell(ui, name_width, RichText::new(option.label()))
                        .on_hover_text(option.label());
                    for theme in &themes[..visible] {
                        let on = option.enabled(theme);
                        let ink = if on {
                            ui.visuals().hyperlink_color
                        } else {
                            ui.visuals().weak_text_color()
                        };
                        cell(
                            ui,
                            theme_width,
                            RichText::new(if on { "On" } else { "–" }).color(ink),
                        )
                        .on_hover_text(format!(
                            "{} · {}",
                            theme.name,
                            if on { "Enabled" } else { "Disabled" }
                        ));
                    }
                    cell(
                        ui,
                        count_width,
                        muted(format!("{count} / {}", themes.len())),
                    );
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (label, value) in [("Keep", None), ("On", Some(true)), ("Off", Some(false))]
                    {
                        if tab(
                            ui,
                            label,
                            self.component_edits.get(&option).copied() == value,
                            48.0,
                        )
                        .clicked()
                        {
                            if let Some(on) = value {
                                self.component_edits.insert(option, on);
                            } else {
                                self.component_edits.remove(&option);
                            }
                        }
                    }
                });
            });
        }
        ui.separator();
        ui.label(muted("Frosted glass pointers use the Windows desktop component. Theme changes take effect the next time you apply a theme."));
        if save {
            let result = self
                .library
                .update_components(&self.component_edits)
                .and_then(|library| {
                    self.store.save(&library)?;
                    self.library = library;
                    Ok(())
                });
            match result {
                Ok(()) => {
                    if let Some(draft) = &mut self.draft {
                        for (&option, &on) in &self.component_edits {
                            option.set(&mut draft.original, on);
                            option.set(&mut draft.theme, on);
                        }
                    }
                    self.component_edits.clear();
                    self.message = Some((
                        "Components updated".into(),
                        format!(
                            "Saved the component choices for all {} themes and future themes.",
                            themes.len()
                        ),
                    ));
                }
                Err(e) => {
                    self.message = Some(("Could not update components".into(), format!("{e:#}")))
                }
            }
        }
    }
}
