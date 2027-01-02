use super::*;
impl Lens {
    pub(super) fn detail(
        &mut self,
        home: bool,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        action: &mut Option<Action>,
    ) {
        let ix = self.index.as_ref().unwrap();
        let mut change = None;
        let mut anchor = None;
        if let Some(path) = self.selected.clone() {
            if let Some(entry) = self
                .ids
                .iter()
                .map(|i| &ix.entries[*i])
                .find(|e| e.note.path == path)
            {
                if ui
                    .button(if home {
                        "Close"
                    } else {
                        "‹  Back to results"
                    })
                    .clicked()
                {
                    self.selected = None;
                    return;
                }
                ui.add_space(5.);
                ScrollArea::vertical()
                    .id_salt(("detail", &path))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 5.;
                        ui.add(
                            egui::Label::new(
                                RichText::new(&entry.note.display_title)
                                    .size(21.)
                                    .color(pal.text),
                            )
                            .wrap(),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{}  ·  {}",
                                scope_label(&entry.scope),
                                entry.domains.join(" · ")
                            ))
                            .size(14.)
                            .color(pal.accent),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{}   ·   {}",
                                entry.note.assistant.as_deref().unwrap_or("Local"),
                                entry.activity_label()
                            ))
                            .size(13.)
                            .color(pal.text_secondary),
                        );
                        if !entry.evidence.is_empty() {
                            ui.label(
                                RichText::new(&entry.evidence)
                                    .size(13.)
                                    .color(pal.text_secondary),
                            );
                        }
                        let cited = self.ask.results.iter().find(|s| s.path == path);
                        if let Some(citation) = cited {
                            ui.label(
                                RichText::new(format!("Cited passage · line {}", citation.line))
                                    .color(pal.accent),
                            );
                            ui.add(egui::Label::new(&citation.excerpt).wrap().selectable(true));
                        }
                        if self.traveling {
                            if let Some(dates) = self.travel.dates(&path) {
                                ui.label(
                                    RichText::new("Current text · activity dates only")
                                        .color(pal.accent),
                                );
                                if let Some(day) = dates.created {
                                    ui.label(format!("Created  {day}"));
                                }
                                if let Some(day) = dates.updated {
                                    ui.label(format!("Updated  {day}"));
                                }
                                for day in &dates.archived {
                                    ui.label(format!("Recorded revision  {day}"));
                                }
                            }
                        }
                        if ui
                            .button("Focus on connections")
                            .on_hover_text(
                                "Show this memory and its direct links inside this scope",
                            )
                            .clicked()
                        {
                            anchor = Some(path.clone());
                        }
                        ui.add_space(5.);
                        let body = if cited
                            .is_some_and(|hit| hit.excerpt.trim() == entry.excerpt().trim())
                        {
                            ""
                        } else {
                            entry.excerpt()
                        };
                        if !body.is_empty() {
                            ui.separator();
                            ui.add_space(5.);
                        }
                        for paragraph in body.split("\n\n").filter(|p| !p.is_empty()) {
                            let mut text = egui::text::LayoutJob::default();
                            for (i, part) in paragraph.split("**").enumerate() {
                                let emphasis = i % 2 == 1;
                                text.append(
                                    part,
                                    0.,
                                    egui::TextFormat {
                                        font_id: egui::FontId::proportional(15.5),
                                        color: if emphasis { pal.accent } else { pal.text },
                                        ..Default::default()
                                    },
                                );
                            }
                            ui.add(egui::Label::new(text).wrap().selectable(true));
                            ui.add_space(5.);
                        }
                        ui.separator();
                        ui.label(RichText::new("Source").size(14.).color(pal.text_secondary));
                        ui.add(
                            egui::Label::new(
                                RichText::new(&path).size(13.).color(pal.text_secondary),
                            )
                            .wrap()
                            .selectable(true),
                        );
                        ui.add_space(4.);
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("ID  {}", entry.note.metadata.id))
                                    .monospace()
                                    .size(11.5)
                                    .color(pal.text_secondary),
                            )
                            .wrap()
                            .selectable(true),
                        );
                        let links = self.scene.related(&path);
                        if !links.is_empty() {
                            ui.strong("Linked in this selection");
                        }
                        for related in links {
                            if ui.link(&related.title).clicked() {
                                change = Some(related.path.clone());
                            }
                        }
                        if ui
                            .button("Open original in Memories")
                            .on_hover_text(
                                "Leave the lens to see all links, edit or review history",
                            )
                            .clicked()
                        {
                            *action = Some(Action::Original(path));
                        }
                    });
                if let Some(path) = change {
                    self.selected = Some(path);
                    ui.ctx().request_repaint();
                }
            }
        }
        if let Some(p) = anchor {
            self.focus_on(p);
            self.selected = None;
            ui.ctx().request_repaint();
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn results(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        list: egui::Rect,
        jump: bool,
        hovered: Option<String>,
        open: &mut Option<String>,
        action: &mut Option<Action>,
    ) {
        if self.selected.is_some() {
            self.scene.list_hover = None;
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(list)
                    .layout(Layout::top_down(Align::Min)),
                |ui| {
                    ui.set_clip_rect(list.intersect(ui.clip_rect()));
                    self.detail(false, ui, pal, action);
                },
            );
            return;
        }
        let ix = self.index.as_ref().unwrap();
        let mut omit = None;
        let mut hover_list = None;
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(list)
                .layout(Layout::top_down(Align::Min)),
            |ui| {
                ui.set_clip_rect(list.intersect(ui.clip_rect()));
                ui.spacing_mut().item_spacing.y = 2.;
                let cited = self.ask.mode.is_some();
                let can_omit = !cited && self.filter.scope != Scope::Universe && !self.traveling;
                let row_h = if cited { 120. } else { 61. };
                let mut scroll = ScrollArea::vertical().id_salt((
                    "lens_results",
                    self.filter.scope.label(),
                    &self.filter.domain,
                    &self.filter.query,
                ));
                if jump {
                    let y = self.cursor.unwrap_or(0) as f32 * (row_h + ui.spacing().item_spacing.y);
                    scroll = scroll.vertical_scroll_offset((y - list.height() * 0.4).max(0.));
                }
                scroll.auto_shrink([false, false]).show_rows(
                    ui,
                    row_h,
                    self.ids.len(),
                    |ui, rows| {
                        for r in rows {
                            let e = &ix.entries[self.ids[r]];
                            let path = &e.note.path;
                            let hot = self.cursor == Some(r)
                                || self.selected.as_ref() == Some(path)
                                || hovered.as_ref() == Some(path);
                            let col = galaxy::color(if self.scene.by_assistant {
                                e.note.assistant.as_deref().unwrap_or("Local")
                            } else {
                                &e.domains[0]
                            });
                            ui.push_id(path, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 7.;
                                    let (rect, b) = ui.allocate_exact_size(
                                        vec2(
                                            (ui.available_width()
                                                - if can_omit { 63. } else { 4. })
                                            .max(48.),
                                            row_h,
                                        ),
                                        egui::Sense::click(),
                                    );
                                    let citation =
                                        self.ask.results.iter().find(|s| s.path == *path);
                                    let sub = if let Some(c) = citation {
                                        format!("Source {}   ·   Line {}", r + 1, c.line)
                                    } else {
                                        format!(
                                            "{} · {} · {}",
                                            e.domains.join(" / "),
                                            e.scope.label(),
                                            e.note.assistant.as_deref().unwrap_or("Local")
                                        )
                                    };
                                    b.widget_info(|| {
                                        egui::WidgetInfo::labeled(
                                            egui::WidgetType::Button,
                                            true,
                                            format!("{} · {sub}", e.note.display_title),
                                        )
                                    });
                                    let paint = ui.painter();
                                    let lit = hot || b.hovered() || b.has_focus();
                                    if lit {
                                        paint.rect_filled(
                                            rect.shrink2(vec2(0., 2.)),
                                            5.,
                                            if b.is_pointer_button_down_on() {
                                                ui.visuals().selection.bg_fill
                                            } else {
                                                pal.surface_hover
                                            },
                                        );
                                    }
                                    if self.cursor == Some(r) {
                                        paint.rect_stroke(
                                            rect.shrink(1.),
                                            5.,
                                            ui.visuals().selection.stroke,
                                            egui::StrokeKind::Inside,
                                        );
                                    }
                                    paint.hline(
                                        rect.left()
                                            ..=rect.right() + if can_omit { 63. } else { 0. },
                                        rect.bottom(),
                                        egui::Stroke::new(1_f32, pal.border),
                                    );
                                    paint.circle_filled(
                                        rect.left_center()
                                            + vec2(8., if cited { -31. } else { -10. }),
                                        3.5,
                                        col,
                                    );
                                    let x = rect.left_center()
                                        + vec2(21., if cited { -21. } else { 0. });
                                    theme::clipped(
                                        ui,
                                        x - vec2(0., 11.),
                                        rect.width() - 26.,
                                        &e.note.display_title,
                                        15.,
                                        if lit { pal.accent } else { pal.text },
                                    );
                                    theme::clipped(
                                        ui,
                                        x + vec2(0., 11.),
                                        rect.width() - 26.,
                                        &sub,
                                        13.,
                                        pal.text_secondary,
                                    );
                                    if let Some(c) = citation {
                                        let mut job = egui::text::LayoutJob::simple(
                                            c.excerpt.replace('\n', " "),
                                            egui::FontId::proportional(14.),
                                            pal.text,
                                            rect.width() - 10.,
                                        );
                                        job.wrap.max_rows = 3;
                                        let galley = ui.fonts(|f| f.layout_job(job));
                                        paint.galley(
                                            rect.left_top() + vec2(6., 55.),
                                            galley,
                                            pal.text,
                                        );
                                    }
                                    theme::focus_ring(ui, &b);
                                    let b = b.on_hover_text(format!(
                                        "{}\n{}\n{}\n{}",
                                        e.note.display_title, path, sub, e.evidence
                                    ));
                                    if b.clicked() {
                                        *open = Some(path.clone());
                                    }
                                    if b.hovered() || b.has_focus() {
                                        hover_list = Some(path.clone());
                                    }
                                    if can_omit {
                                        let button = ui.button("Omit").on_hover_text(format!(
                                            "Omit {} from this selection. The original stays in the vault.",
                                            e.note.display_title
                                        ));
                                        button.ctx.accesskit_node_builder(button.id, |node| {
                                            node.set_label(format!("Omit {}", e.note.display_title));
                                        });
                                        if button.clicked() {
                                            omit = Some(path.clone());
                                        }
                                    }
                                });
                            });
                        }
                    },
                );
            },
        );
        if self.scene.list_hover != hover_list {
            self.scene.list_hover = hover_list;
            ui.ctx().request_repaint();
        }
        if let Some(path) = omit {
            self.filter.omitted.insert(path);
            self.preview = None;
            ui.ctx().request_repaint();
        }
    }
}
