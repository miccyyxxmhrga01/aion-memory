use aion_core::{
    compile_context_pack, desktop_paste_instructions, mcp_config_json, ContextPack, Vault,
    ASSISTANTS,
};
use eframe::egui::{self, Align, Frame, Layout, Margin, RichText, ScrollArea, TextEdit};

use crate::theme::ThemePalette;

pub struct ConnectState {
    pub pack: Option<ContextPack>,
    pub assistant: String,
    pub paste_assistant: String,
    pub dirty: bool,
}

impl Default for ConnectState {
    fn default() -> Self {
        Self {
            pack: None,
            assistant: "Claude".to_string(),
            paste_assistant: "Gemini".to_string(),
            dirty: true,
        }
    }
}

impl ConnectState {
    pub fn invalidate(&mut self) {
        self.dirty = true;
    }

    fn ensure_loaded(&mut self, vault: &Vault) {
        if self.pack.is_none() || self.dirty {
            self.pack = Some(compile_context_pack(vault));
            self.dirty = false;
        }
    }
}

pub enum ConnectAction {
    Copied(String),
}

pub fn show_connect(
    ctx: &egui::Context,
    pal: &ThemePalette,
    vault: &Vault,
    state: &mut ConnectState,
) -> Option<ConnectAction> {
    state.ensure_loaded(vault);
    let mut action = None;

    egui::CentralPanel::default()
        .frame(Frame::new().inner_margin(Margin::symmetric(32, 24)))
        .show(ctx, |ui| {
            ui.heading(RichText::new("Connect").size(26.0).strong().color(pal.text));
            ui.label(
                RichText::new(
                    "Copy a context pack for web AIs, configure the native Rust MCP server, or press Ctrl+V to save a Gemini/ChatGPT fact.",
                )
                .size(13.0)
                .color(pal.text_secondary),
            );
            ui.add_space(16.0);

            ScrollArea::vertical().show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 14.0;

                if let Some(ref pack) = state.pack {
                    Frame::new().inner_margin(Margin::symmetric(0, 16))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("Context pack").size(15.5).strong().color(pal.text));
                                    ui.label(
                                        RichText::new(format!(
                                            "{} chars  ·  ~{} tokens  ·  {} sections",
                                            pack.char_count, pack.token_estimate, pack.sections.len()
                                        ))
                                        .size(12.0)
                                        .color(pal.text_muted),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Copy Context Pack")
                                                    .size(12.5)
                                                    .strong()
                                                    .color(pal.accent),
                                            ),
                                        )
                                        .clicked()
                                    {
                                        ctx.copy_text(pack.markdown.clone());
                                        action = Some(ConnectAction::Copied("Context pack copied.".into()));
                                    }
                                    if ui.button("Refresh").clicked() {
                                        state.dirty = true;
                                    }
                                });
                            });
                            ui.add_space(8.0);
                            ui.horizontal_wrapped(|ui| {
                                for sec in &pack.sections {
                                    Frame::new().inner_margin(Margin::symmetric(10, 3))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(format!("{} ({})", sec.title, sec.count))
                                                    .size(11.0)
                                                    .color(pal.accent),
                                            );
                                        });
                                }
                            });
                            ui.add_space(8.0);
                            let mut preview = pack.markdown.clone();
                            ScrollArea::vertical().id_salt("connect_preview").max_height(140.0).show(ui, |ui| {
                                ui.add(TextEdit::multiline(&mut preview).frame(false).code_editor().interactive(false).margin(Margin::same(10)).desired_width(f32::INFINITY));
                            });
                        });
                }

                Frame::new().inner_margin(Margin::symmetric(0, 16))
                    .show(ui, |ui| {
                        let exe = std::env::current_exe()
                            .unwrap_or_else(|_| std::path::PathBuf::from("aion-native.exe"));
                        let snippet = mcp_config_json(&exe, vault.root(), &state.assistant);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("MCP configuration").size(15.5).strong().color(pal.text));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.button("Copy JSON").clicked() {
                                    ctx.copy_text(snippet.clone());
                                    action = Some(ConnectAction::Copied(format!("MCP JSON for {} copied.", state.assistant)));
                                }
                            });
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            for &a in ASSISTANTS {
                                let selected = state.assistant == a;
                                if ui
                                    .add(
                                        egui::Button::new(RichText::new(a).size(12.0).color(if selected { pal.accent } else { pal.text_secondary })),
                                    )
                                    .clicked()
                                {
                                    state.assistant = a.to_string();
                                }
                            }
                        });
                        ui.add_space(8.0);
                        let mut code = snippet;
                        ScrollArea::vertical().id_salt("connect_code").max_height(150.0).show(ui, |ui| {
                                ui.add(TextEdit::multiline(&mut code).frame(false).code_editor().interactive(false).margin(Margin::same(10)).desired_width(f32::INFINITY));
                            });
                    });

                Frame::new().inner_margin(Margin::symmetric(0, 16))
                    .show(ui, |ui| {
                        let prompt = desktop_paste_instructions(&state.paste_assistant);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Chat handoff").size(15.5).strong().color(pal.text));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.button("Copy instructions").clicked() {
                                    ctx.copy_text(prompt.clone());
                                    action = Some(ConnectAction::Copied(format!("{} paste instructions copied.", state.paste_assistant)));
                                }
                            });
                        });
                        ui.horizontal(|ui| {
                            for a in ["Gemini", "ChatGPT"] {
                                let sel = state.paste_assistant == a;
                                if crate::theme::choice(ui, sel, RichText::new(a).color(if sel { pal.accent } else { pal.text_secondary })).clicked() {
                                    state.paste_assistant = a.to_string();
                                }
                            }
                            ui.label(RichText::new("  ·  Press Ctrl+V on Home or Connect to save.").size(12.0).color(pal.text_muted));
                        });
                    });
            });
        });

    action
}
