use super::*;
use egui::{Rect, Stroke, Ui};
use galaxy::Form;

fn section(ui: &mut Ui, rect: Rect, render: impl FnOnce(&mut Ui)) {
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            ui.set_clip_rect(rect.intersect(ui.clip_rect()));
            render(ui)
        },
    );
}

fn eyebrow(ui: &mut Ui, p: &ThemePalette, label: &str) {
    ui.label(
        RichText::new(label)
            .size(12.)
            .color(p.text_muted)
            .extra_letter_spacing(1.3),
    );
}

impl Lens {
    pub fn show(
        &mut self,
        ctx: &Context,
        p: &ThemePalette,
        vault: &Vault,
        snapshot: &VaultSnapshot,
        placed: &[PlacedNode],
        paused: bool,
    ) -> Option<Action> {
        self.index.get_or_insert_with(|| Index::load(vault));
        self.refresh(snapshot, placed);
        let paused = paused || ctx.input(|i| !i.focused || i.viewport().minimized == Some(true));
        if !self.blocked && ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::J)) {
            self.focus_ask = true;
            self.preview = None;
        }
        let mut action = None;
        let mut open = None;
        egui::CentralPanel::default()
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                if self.blocked {
                    ui.disable();
                }
                if self.preview.is_some() {
                    self.review(ui, p, vault, &mut action);
                    return;
                }
                let full = ui.available_rect_before_wrap();
                let wide = full.width() >= 1050.;
                let rule = Stroke::new(1_f32, p.border);
                let mut canvas = full;
                if wide {
                    let mut rail = full;
                    rail.max.x = rail.min.x + (full.width() * 0.165).clamp(192., 234.);
                    canvas.min.x = rail.right();
                    ui.painter().rect_filled(rail, 0., p.elevated);
                    ui.painter().vline(rail.right(), rail.y_range(), rule);
                    section(ui, rail.shrink2(vec2(14., 16.)), |ui| self.rail(ui, p));
                } else {
                    let mut top = canvas;
                    top.max.y = top.top() + 51.;
                    canvas.min.y = top.bottom();
                    section(ui, top.shrink2(vec2(12., 7.)), |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.label(RichText::new("Context Lens").size(18.));
                            self.pick_scope(ui, 183.);
                            self.pick_domain(ui);
                            self.filter_box(ui, ui.available_width().min(240.) - 10.);
                        })
                        .inner
                    });
                    ui.painter().hline(full.x_range(), top.bottom(), rule);
                }
                self.refresh(snapshot, placed);
                self.tick(ctx, vault, paused);
                let mut right = canvas;
                right.min.x = right.right() - (full.width() * 0.224).clamp(264., 350.);
                canvas.max.x = right.left();
                ui.painter().rect_filled(right, 0., p.elevated);
                ui.painter().vline(right.left(), right.y_range(), rule);
                let jump = self.keyboard(ctx, &mut open);
                let mut hovered = None;
                let mut graph = canvas.shrink2(vec2(14., 13.));
                let mut tabs = graph;
                tabs.max.y = tabs.top() + 35.;
                section(ui, tabs, |ui| self.form_bar(ui, p));
                graph.min.y = tabs.bottom() + 2.;
                let mut input = graph;
                input.min.y = input.bottom() - 48.;
                section(ui, input, |ui| self.composer(ui, p, vault));
                graph.max.y = input.top() - 5.;
                if self.traveling {
                    if self.time_dirty {
                        self.tick(ctx, vault, paused);
                    }
                    let mut strip = graph;
                    strip.min.y = strip.bottom() - if strip.width() < 555. { 119. } else { 101. };
                    graph.max.y = strip.top();
                    section(ui, strip, |ui| self.scrubber(ui, p));
                }
                if self.scope_ids.is_empty() {
                    ui.painter().text(
                        graph.center(),
                        egui::Align2::CENTER_CENTER,
                        if self.filter.omitted.is_empty() {
                            "No active memories in this scope"
                        } else {
                            "All memories omitted"
                        },
                        egui::FontId::proportional(16.),
                        p.text_secondary,
                    );
                } else {
                    let ix = self.index.as_ref().unwrap();
                    let selected = self.selected.as_deref().or_else(|| {
                        self.cursor
                            .and_then(|i| self.ids.get(i))
                            .map(|&id| ix.entries[id].note.path.as_str())
                    });
                    let pick = self.scene.draw(ui, graph, selected, paused, p);
                    hovered = pick.hovered;
                    if let Some(path) = pick.clicked {
                        open = Some(path);
                    }
                }
                section(ui, right.shrink2(vec2(13., 14.)), |ui| {
                    ui.spacing_mut().item_spacing.y = 7.;
                    ui.spacing_mut().button_padding.x = 8.;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.;
                        let heading = if self.ask.mode.is_some() {
                            "Sources"
                        } else {
                            "Memories"
                        };
                        if theme::choice(
                            ui,
                            !self.view_settings,
                            format!("{}  {}", heading, self.ids.len()),
                        )
                        .clicked()
                        {
                            self.view_settings = false;
                            self.selected = None;
                        }
                        if theme::choice(ui, self.view_settings, "Inspector")
                            .on_hover_text("Graph appearance, grouping and motion")
                            .clicked()
                        {
                            self.view_settings = true;
                            self.scene.list_hover = None;
                        }
                    });
                    ui.add_space(2.);
                    if self.view_settings {
                        self.inspector(ui, p, &mut action);
                        return;
                    }
                    self.focus_bar(ui, p);
                    let mut list = ui.available_rect_before_wrap();
                    let mut footer = list;
                    footer.min.y = footer.bottom()
                        - if self.filter.omitted.is_empty() {
                            60.
                        } else {
                            95.
                        };
                    list.max.y = footer.top() - 4.;
                    section(ui, footer, |ui| {
                        ui.spacing_mut().item_spacing.y = 4.;
                        if !self.filter.omitted.is_empty()
                            && ui
                                .button(format!("Restore {} omitted", self.filter.omitted.len()))
                                .clicked()
                        {
                            self.filter.omitted.clear();
                            self.preview = None;
                            ui.ctx().request_repaint();
                        }
                        let can = self.filter.scope != Scope::Universe
                            && !self.ids.is_empty()
                            && !self.traveling
                            && !self.ask.pending()
                            && self.ask.error.is_none()
                            && self.previous.as_ref() == Some(&self.filter);
                        if ui
                            .add_enabled_ui(can, |ui| theme::primary(ui, "Review context"))
                            .inner
                            .clicked()
                        {
                            self.preview = self
                                .index
                                .as_ref()
                                .unwrap()
                                .preview_paths(&self.filter, &self.paths());
                            ui.ctx().request_repaint();
                        }
                        let hint = if self.traveling {
                            "Exit Time Travel to export"
                        } else if self.filter.scope == Scope::Universe {
                            "Choose a project to export"
                        } else {
                            "Review before copying"
                        };
                        ui.label(RichText::new(hint).size(12.5).color(p.text_muted));
                    });
                    if self.ask.pending() || self.ask.error.is_some() || self.ids.is_empty() {
                        section(ui, list, |ui| {
                            ui.add_space(12.);
                            let status = if self.ask.pending() {
                                "Searching local memories…"
                            } else if let Some(msg) = &self.ask.error {
                                msg
                            } else if self.traveling && self.travel.days().is_empty() {
                                "Exit Time Travel to see undated memories."
                            } else if self.scope_ids.is_empty() && self.filter.omitted.is_empty() {
                                "Choose another project or create a memory."
                            } else if self.ask.mode.is_some() {
                                "No cited passages in this scope. Try another question."
                            } else {
                                "No matches. Change project or reset focus."
                            };
                            ui.label(RichText::new(status).color(p.text_secondary));
                        });
                    } else if list.is_positive() {
                        self.results(ui, p, list, jump, hovered, &mut open, &mut action);
                    }
                });
            });
        if let Some(path) = open {
            self.view_note(path);
            ctx.request_repaint();
        }
        action
    }

    fn form_bar(&mut self, ui: &mut Ui, p: &ThemePalette) {
        ui.spacing_mut().item_spacing.x = 5.;
        let compact = ui.available_width() < 550.;
        ui.spacing_mut().button_padding.x = if compact { 6. } else { 11. };
        ui.horizontal_centered(|ui| {
            for (form, label) in [
                (Form::Galaxy, "Galaxies"),
                (Form::Brain, "Brain"),
                (Form::Timeline, "Timeline"),
            ] {
                if theme::choice(ui, self.scene.form == form, label).clicked() {
                    self.scene.form = form;
                    if form == Form::Timeline && !self.traveling {
                        self.set_travel(true);
                    }
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::choice(
                    ui,
                    self.traveling,
                    if compact { "Time" } else { "Time travel" },
                )
                .on_hover_text("Scrub recorded activity across any layout")
                .clicked()
                {
                    self.set_travel(!self.traveling);
                }
                if ui
                    .button(if compact { "Reset" } else { "Reset view" })
                    .on_hover_text("Restore orbit, zoom and pan")
                    .clicked()
                {
                    self.scene.reset();
                }
                if ui.available_width() > 180. {
                    ui.label(
                        RichText::new(format!(
                            "{} visible",
                            self.scene
                                .visible
                                .as_ref()
                                .map_or(self.scope_ids.len(), BTreeSet::len)
                        ))
                        .color(p.text_muted)
                        .size(13.),
                    );
                }
            });
        });
    }

    fn set_travel(&mut self, enabled: bool) {
        self.traveling = enabled;
        if !self.time_dirty {
            self.scene.sync_history(&self.travel, enabled);
        }
        self.travel.pause();
        self.time_changed();
    }

    fn focus_bar(&mut self, ui: &mut Ui, p: &ThemePalette) {
        let active = self.focused() || self.ask.pending() || self.ask.error.is_some();
        ui.horizontal(|ui| {
            let status = if self.ask.mode.is_some() {
                if self.ask.results.len() == 1 {
                    "Cited passage"
                } else {
                    "Cited passages"
                }
            } else if self.anchor.is_some() {
                "Connections"
            } else if self.filter.domain.is_some() {
                "Domain focus"
            } else if !self.filter.query.is_empty() {
                "Task focus"
            } else if self.filter.scope != Scope::Universe {
                "Project focus"
            } else {
                "All projects"
            };
            ui.label(RichText::new(status).size(13.).color(if active {
                p.accent
            } else {
                p.text_secondary
            }));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if active {
                    if ui.button("Reset focus").clicked() {
                        self.reset_focus();
                        ui.ctx().request_repaint();
                    }
                } else if ui
                    .button("Focus mode")
                    .on_hover_text("Select a project, choose a domain or type a task · Ctrl+K")
                    .clicked()
                {
                    if let Some(path) = self.selected.clone() {
                        self.focus_on(path);
                        self.selected = None;
                    } else {
                        self.focus_search();
                    }
                    ui.ctx().request_repaint();
                }
            });
        });
        ui.separator();
    }

    fn review(
        &mut self,
        ui: &mut Ui,
        p: &ThemePalette,
        vault: &Vault,
        action: &mut Option<Action>,
    ) {
        Frame::new().inner_margin(Margin::symmetric(24,16)).show(ui,|ui|{
            ui.horizontal(|ui|{
                ui.heading("Context Lens");
                if ui.button("Back to map").clicked(){self.preview=None;}
            });
            if !self.blocked && ui.input(|i|i.key_pressed(egui::Key::Escape)){self.preview=None;}
            let Some(text)=&self.preview else{return};
            ui.label(RichText::new("Review the full current notes. Links are omitted. Nothing is sent automatically.").color(p.text_secondary));
            ui.horizontal_wrapped(|ui|{
                if theme::primary(ui,"Copy reviewed context").clicked(){
                    // Re-read the exact allowlist even if the file watcher missed an event.
                    if Index::load(vault).preview_paths(&self.filter,&self.paths()).as_ref()==Some(text) {
                        ui.ctx().copy_text(text.clone());
                        *action=Some(Action::Copied);
                    } else {*action=Some(Action::Changed);}
                }
                ui.label(format!("{}   ·   {} characters",memory_count(self.ids.len()),text.chars().count()));
            });
            ui.separator();
            ScrollArea::vertical().id_salt("review_text").show(ui,|ui|{
                ui.set_max_width(980.);
                ui.add(egui::Label::new(RichText::new(text).monospace().color(p.text)).wrap().selectable(true));
            });
        });
    }

    fn pick_scope(&mut self, ui: &mut Ui, width: f32) {
        let mut scope = self.filter.scope.clone();
        let picker = egui::ComboBox::from_id_salt("lens_scope")
            .width(width)
            .truncate()
            .selected_text(scope_label(&scope))
            .show_ui(ui, |ui| {
                ui.set_max_width(360.);
                ui.selectable_value(&mut scope, Scope::Universe, "All projects");
                for item in &self.index.as_ref().unwrap().scopes {
                    ui.selectable_value(&mut scope, item.clone(), scope_label(item));
                }
            })
            .response;
        picker.ctx.accesskit_node_builder(picker.id, |node| {
            node.set_label(format!("Context scope, {}", scope_label(&scope)));
        });
        if scope != self.filter.scope {
            self.switch_scope(scope);
        }
    }
    fn pick_domain(&mut self, ui: &mut Ui) {
        let picker = egui::ComboBox::from_id_salt("compact_domain")
            .width(135.)
            .truncate()
            .selected_text(self.filter.domain.as_deref().unwrap_or("Domains"))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.filter.domain, None, "All domains");
                for (d, n) in &self.counts {
                    ui.selectable_value(
                        &mut self.filter.domain,
                        Some(d.clone()),
                        format!("{d}   {n}"),
                    );
                }
            })
            .response;
        picker.ctx.accesskit_node_builder(picker.id, |node| {
            node.set_label(format!(
                "Domain, {}",
                self.filter.domain.as_deref().unwrap_or("All domains")
            ));
        });
    }
    fn filter_box(&mut self, ui: &mut Ui, width: f32) {
        let edit = ui.add(
            egui::TextEdit::singleline(&mut self.filter.query)
                .desired_width((width - 20.).max(80.))
                .margin(Margin::symmetric(9, 7))
                .hint_text("Filter by task or text"),
        );
        edit.ctx
            .accesskit_node_builder(edit.id, |node| node.set_label("Filter by task or text"));
        if self.focus_query {
            edit.request_focus();
            self.focus_query = false;
        }
        edit.on_hover_text("Focus on a task or keyword within this scope · Ctrl+K");
    }

    fn rail(&mut self, ui: &mut Ui, p: &ThemePalette) {
        ui.spacing_mut().item_spacing.y = 8.;
        ui.label(RichText::new("Context Lens").size(19.).color(p.text));
        ui.add_space(2.);
        self.pick_scope(ui, ui.available_width());
        self.filter_box(ui, ui.available_width());
        ui.add_space(8.);
        ScrollArea::vertical()
            .id_salt("domains")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.;
                eyebrow(ui, p, "DOMAINS");
                ui.add_space(4.);
                for (name, n) in std::iter::once((None, self.total))
                    .chain(self.counts.iter().map(|(s, n)| (Some(s.as_str()), *n)))
                {
                    let chosen = self.filter.domain.as_deref() == name;
                    let label = name.unwrap_or("All domains");
                    let (rect, b) = ui.allocate_exact_size(
                        vec2(ui.available_width() - 3., 30.),
                        egui::Sense::click(),
                    );
                    b.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::Button,
                            true,
                            chosen,
                            format!("{label}, {}", memory_count(n)),
                        )
                    });
                    let paint = ui.painter();
                    if chosen || b.hovered() || b.has_focus() {
                        paint.rect_filled(
                            rect,
                            6.,
                            if chosen {
                                ui.visuals().selection.bg_fill
                            } else {
                                p.surface_hover
                            },
                        );
                    }
                    if let Some(d) = name {
                        paint.circle_filled(
                            rect.left_center() + vec2(12., 0.),
                            4.,
                            galaxy::color(d),
                        );
                    } else {
                        for y in [-3., 3.] {
                            for x in [9., 15.] {
                                paint.circle_filled(rect.left_center() + vec2(x, y), 2., p.accent);
                            }
                        }
                    }
                    let right = paint.text(
                        rect.right_center() - vec2(8., 0.),
                        egui::Align2::RIGHT_CENTER,
                        n,
                        egui::FontId::proportional(13.),
                        if chosen { p.accent } else { p.text_muted },
                    );
                    let start = rect.left_center() + vec2(26., 0.);
                    theme::clipped(
                        ui,
                        start,
                        right.left() - start.x - 4.,
                        label,
                        14.,
                        if chosen { p.accent } else { p.text },
                    );
                    theme::focus_ring(ui, &b);
                    if b.on_hover_text(format!("{label} · {}", memory_count(n)))
                        .clicked()
                    {
                        self.filter.domain = name.filter(|_| !chosen).map(str::to_owned);
                    }
                }
                ui.add_space(9.);
                ui.separator();
                ui.add_space(8.);
                eyebrow(
                    ui,
                    p,
                    if self.traveling {
                        "ON THIS DAY"
                    } else {
                        "RECENT ACTIVITY"
                    },
                );
                ui.add_space(4.);
                if self.recent.is_empty() && !self.ids.is_empty() {
                    ui.label(RichText::new("No dated activity").color(p.text_muted));
                }
                let mut open = None;
                let ix = self.index.as_ref().unwrap();
                for &id in self
                    .recent
                    .iter()
                    .filter(|&&id| {
                        !self.traveling || self.travel.changed().contains(&ix.entries[id].note.path)
                    })
                    .take(4)
                {
                    let e = &ix.entries[id];
                    let (r, b) = ui.allocate_exact_size(
                        vec2(ui.available_width() - 3., 44.),
                        egui::Sense::click(),
                    );
                    b.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Button,
                            true,
                            &e.note.display_title,
                        )
                    });
                    if b.hovered() || b.has_focus() {
                        ui.painter().rect_filled(r, 5., p.surface_hover);
                    }
                    theme::clipped(
                        ui,
                        r.left_center() + vec2(4., -10.),
                        r.width() - 6.,
                        &e.note.display_title,
                        13.5,
                        p.text,
                    );
                    theme::clipped(
                        ui,
                        r.left_center() + vec2(4., 9.),
                        r.width() - 6.,
                        &format!(
                            "{}  ·  {}",
                            if self.traveling {
                                self.travel
                                    .date()
                                    .map(|d| d.to_string())
                                    .unwrap_or_default()
                            } else {
                                e.activity_label()
                            },
                            e.note.assistant.as_deref().unwrap_or("Local")
                        ),
                        12.,
                        p.text_muted,
                    );
                    theme::focus_ring(ui, &b);
                    if b.on_hover_text(&e.note.display_title).clicked() {
                        open = Some(e.note.path.clone());
                    }
                }
                if let Some(path) = open {
                    self.view_note(path);
                }
            });
    }

    fn composer(&mut self, ui: &mut Ui, p: &ThemePalette, vault: &Vault) {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 8.;
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.ask.query)
                    .desired_width(ui.available_width() - 120.)
                    .margin(Margin::symmetric(14, 11))
                    .background_color(p.surface)
                    .hint_text("Ask about these memories…"),
            );
            response.ctx.accesskit_node_builder(response.id, |node| {
                node.set_label("Ask Aion about these memories")
            });
            if self.focus_ask {
                response.request_focus();
                self.focus_ask = false;
            }
            let enter = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let resubmit = response.changed()
                && (self.ask.mode.is_some() || self.ask.pending() || self.ask.error.is_some());
            if resubmit {
                self.ask.invalidate();
                self.sync_selection();
            }
            response.on_hover_text("Local passage search in this selection · Ctrl+J");
            let click = ui
                .add_enabled_ui(!self.ask.pending(), |ui| theme::primary(ui, "Ask Aion"))
                .inner
                .on_hover_text("Show cited passages and their connections")
                .clicked();
            if (enter || click) && !self.ask.pending() {
                if self.ask.query.trim().is_empty() {
                    self.focus_ask = true;
                    ui.ctx().request_repaint();
                    return;
                }
                self.travel.pause();
                self.selected = None;
                self.view_settings = false;
                self.ask.invalidate();
                self.sync_selection();
                self.ask.submit(
                    ui.ctx(),
                    vault,
                    &self.filter,
                    self.index.as_ref().unwrap(),
                    &self.ids,
                );
                ui.ctx().request_repaint();
            }
        });
    }

    fn scrubber(&mut self, ui: &mut Ui, p: &ThemePalette) {
        ui.spacing_mut().item_spacing = vec2(5., 3.);
        ui.spacing_mut().button_padding.x = 8.;
        let days = self.travel.days();
        if days.is_empty() {
            ui.label(RichText::new("No dated activity").color(p.accent));
            ui.label(
                RichText::new("These notes have no recorded dates or revisions.")
                    .color(p.text_secondary),
            );
            if ui.button("Exit time travel").clicked() {
                self.set_travel(false);
            }
            return;
        };
        let (first, last) = self.travel.range();
        let mut pos = self.travel.position();
        let before = pos;
        let narrow = ui.available_width() < 555.;
        let day = self.travel.date().unwrap();
        let stat = self.travel.counts();
        let event = format!(
            "{} new  ·  {} {}  ·  {} {}",
            stat.created,
            stat.updated,
            if stat.updated == 1 { "edit" } else { "edits" },
            stat.archived,
            if stat.archived == 1 {
                "revision"
            } else {
                "revisions"
            },
        );
        ui.horizontal(|ui| {
            let step = ui
                .add_enabled(pos > first, egui::Button::new("‹"))
                .on_hover_text("Previous recorded day");
            step.ctx
                .accesskit_node_builder(step.id, |node| node.set_label("Previous recorded day"));
            if step.clicked() {
                self.travel.step(-1);
            }
            if ui
                .add_enabled(
                    last > first,
                    egui::Button::new(if self.travel.playing() {
                        "Pause"
                    } else {
                        "Play"
                    }),
                )
                .clicked()
            {
                self.travel.toggle(ui.input(|i| i.time));
            }
            let step = ui
                .add_enabled(pos < last, egui::Button::new("›"))
                .on_hover_text("Next recorded day");
            step.ctx
                .accesskit_node_builder(step.id, |node| node.set_label("Next recorded day"));
            if step.clicked() {
                self.travel.step(1);
            }
            ui.add_space(4.);
            ui.label(
                RichText::new(day.format("%b %e, %Y").to_string())
                    .color(p.accent)
                    .size(15.),
            );
            if !narrow {
                ui.label(RichText::new(&event).color(p.text_secondary).size(13.));
            }
            if ui
                .button("Live")
                .on_hover_text("Return to all current memories")
                .clicked()
            {
                self.set_travel(false);
            }
        });
        if narrow {
            ui.label(RichText::new(event).size(12.5).color(p.text_secondary));
        }
        let (mut lo, mut hi) = (first, last);
        let days = self.travel.days();
        ui.horizontal(|ui| {
            let boundary = |ui: &mut Ui,
                            label: &str,
                            selected: &mut usize,
                            range: std::ops::RangeInclusive<usize>| {
                let picker = egui::ComboBox::from_id_salt(("travel", label))
                    .width(99.)
                    .selected_text(format!("{} {}", label, days[*selected].format("%b %d")))
                    .show_ui(ui, |ui| {
                        for i in range {
                            ui.selectable_value(selected, i, days[i].to_string());
                        }
                    })
                    .response;
                picker.ctx.accesskit_node_builder(picker.id, |node| {
                    node.set_label(format!("{label} {}", days[*selected]));
                });
            };
            boundary(ui, "From", &mut lo, 0..=last);
            ui.spacing_mut().slider_width = (ui.available_width() - 116.).max(75.);
            let scrub = ui
                .add_enabled(
                    last > first,
                    egui::Slider::new(&mut pos, first..=last).show_value(false),
                )
                .on_hover_text("Recorded days · drag to scrub or use arrow keys");
            scrub.ctx.accesskit_node_builder(scrub.id, |node| {
                node.set_label(format!("Recorded day, {}", days[pos]));
            });
            boundary(ui, "To", &mut hi, lo..=days.len() - 1);
        });
        if (lo, hi) != (first, last) {
            self.travel.set_range(lo, hi);
            self.scene.sync_history(&self.travel, self.traveling);
        } else if pos != before {
            self.travel.seek(pos);
        }
        let note = self.travel.notice();
        ui.add(egui::Label::new(RichText::new(&note).color(p.text_muted).size(12.)).truncate())
            .on_hover_text(note);
        if (lo, hi) != (first, last) || before != self.travel.position() {
            self.time_changed();
        }
        if self.travel.playing() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    fn inspector(&mut self, ui: &mut Ui, p: &ThemePalette, action: &mut Option<Action>) {
        ScrollArea::vertical().id_salt("appearance").show(ui,|ui|{
            ui.add_space(6.);
            eyebrow(ui,p,"GROUP GALAXIES BY");
            ui.horizontal(|ui|{
                let changed=ui.selectable_value(&mut self.scene.by_assistant,false,"Domain").changed() |
                    ui.selectable_value(&mut self.scene.by_assistant,true,"Assistant").changed();
                if changed {ui.ctx().request_repaint();}
            });
            ui.add_space(6.);
            ui.separator();
            eyebrow(ui,p,"DISPLAY");
            ui.checkbox(&mut self.scene.labels,"Labels");
            ui.checkbox(&mut self.scene.threads,"Linked paths");
            ui.checkbox(&mut self.scene.glow,"Node glow");
            if ui.button("Theme and settings").clicked(){*action=Some(Action::Settings);}
            ui.add_space(5.);
            ui.separator();
            eyebrow(ui,p,"MOTION");
            if ui.checkbox(&mut self.scene.reduced,"Reduce motion").changed(){
                if self.scene.reduced { self.scene.rotate=false;self.travel.pause(); }
                *action=Some(Action::Reduced(self.scene.reduced));
            }
            ui.add_enabled_ui(!self.scene.reduced,|ui|{
                ui.checkbox(&mut self.scene.rotate,"Auto-rotate");
                ui.add(egui::Slider::new(&mut self.scene.speed,0.1..=2.0).text("Speed").suffix("×"));
            });
            ui.separator();
            ui.label(RichText::new("Drag to orbit, scroll to zoom and Shift-drag to pan. Use ↑ ↓ to select, Enter to open, Esc to go back.").color(p.text_secondary).size(13.));
            if ui.add_enabled(!self.ids.is_empty(),egui::Button::new("Highlight on dashboard")).clicked(){
                *action=Some(Action::Map(self.paths()));
            }
            let n=self.index.as_ref().unwrap().withheld;
            if n>0 {ui.label(RichText::new(format!("{n} withheld across vault")).size(13.).color(p.text_muted)).on_hover_text("Inactive or unconfirmed notes remain available in Memories.");}
        });
    }
}
