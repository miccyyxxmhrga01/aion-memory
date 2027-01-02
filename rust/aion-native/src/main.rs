#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod accretion;
mod brand;
mod cortex_wgpu;
mod memory_info;
mod nerve_routes;
mod sculpture;
mod theme;
mod views;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use aion_core::{automatic, sources, CaptureStatus, Vault, VaultMode, VaultSnapshot, VaultWatcher};
use eframe::egui::{self, Align2, CornerRadius, Frame, Margin, RichText, Stroke};

use sculpture::{place_nodes, BrainPalette, CortexState, PlacedNode, Thread};
use theme::{AppTheme, UserPrefs};
use views::connect::{show_connect, ConnectAction, ConnectState};
use views::drawer::{show_drawer, DrawerAction, DrawerState};
use views::explore::{show_explore, ExploreAction, ExploreState};
use views::home::{show_home, HomeAction};
use views::memories::{show_memories, MemoriesAction, MemoriesFilter};
use views::modals::{
    show_history_modal, show_import_modal, show_new_memory_modal, show_preferences,
    show_search_palette, HistoryModalAction, HistoryModalState, ImportModalAction,
    ImportModalState, NewMemoryState, SettingsAction,
};
use views::organize::{show_organize, OrganizeAction, OrganizeState};
use views::profile::{show_profile, ProfileState};
use views::projects::{show_projects, ProjectsAction, ProjectsState};
use views::sources::{show_sources, SourcesAction, SourcesState};
use views::topbar::{show_topbar, TopBarAction};
use views::{ActivityRange, AppView, Toast};

struct CliArgs {
    mcp: bool,
    choose_vault: bool,
    vault: Option<String>,
    assistant: Option<String>,
}

fn parse_args() -> CliArgs {
    let mut args = std::env::args().skip(1);
    let mut out = CliArgs {
        mcp: false,
        choose_vault: false,
        vault: None,
        assistant: None,
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--mcp" => out.mcp = true,
            "--choose-vault" => out.choose_vault = true,
            "--vault" => out.vault = args.next(),
            "--assistant" => out.assistant = args.next(),
            _ => {}
        }
    }
    out
}

fn main() {
    let cli = parse_args();
    let assistant = cli
        .assistant
        .or_else(|| std::env::var("AION_ASSISTANT").ok());
    let chosen_path = if cli.choose_vault && !cli.mcp {
        let Some(picked) = rfd::FileDialog::new()
            .set_title("Select your AI Memory or Aion starter vault folder")
            .pick_folder()
        else {
            std::process::exit(0);
        };
        Vault::save_preferred_vault(&picked);
        picked
    } else {
        Vault::default_path(cli.vault.as_deref()).unwrap_or_else(|| PathBuf::from("."))
    };
    let vault = match Vault::detect(chosen_path, assistant.clone()) {
        Ok(v) => v,
        Err(err) => {
            eprintln!("Aion error: {err}");
            if cli.mcp {
                std::process::exit(1);
            }
            if let Some(picked) = rfd::FileDialog::new()
                .set_title("Select your AI Memory or Aion starter vault folder")
                .pick_folder()
            {
                match Vault::detect(picked.clone(), assistant) {
                    Ok(v) => {
                        Vault::save_preferred_vault(&picked);
                        v
                    }
                    Err(e) => {
                        eprintln!("Aion error: {e}");
                        std::process::exit(1);
                    }
                }
            } else {
                std::process::exit(1);
            }
        }
    };

    if cli.mcp {
        if let Err(e) = aion_core::mcp::run_stdio(&vault) {
            eprintln!("MCP server error: {e}");
            std::process::exit(1);
        }
        return;
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Aion")
            .with_icon(Arc::new(theme::make_window_icon()))
            .with_inner_size([1280.0, 688.0])
            .with_min_inner_size([760.0, 560.0]),
        centered: true,
        renderer: eframe::Renderer::Wgpu,
        depth_buffer: 32,
        multisampling: 4,
        ..Default::default()
    };

    if let Err(e) = eframe::run_native(
        "Aion",
        options,
        Box::new(move |cc| Ok(Box::new(AionApp::new(cc, vault)))),
    ) {
        eprintln!("Aion GUI error: {e}");
        std::process::exit(1);
    }
}

struct AionApp {
    vault: Vault,
    shared_path: Option<PathBuf>,
    starter_path: Option<PathBuf>,
    snapshot: VaultSnapshot,
    source_threads: Vec<(String, String)>,
    watcher: Option<VaultWatcher>,
    threads: Arc<Vec<Thread>>,
    placed: Arc<Vec<PlacedNode>>,
    prefs: UserPrefs,
    app_theme: AppTheme,
    cortex: CortexState,
    active_view: AppView,
    activity_range: ActivityRange,
    hovered_bin: Option<usize>,
    last_drag_pos: Option<egui::Pos2>,
    drawer: DrawerState,
    explore: ExploreState,
    memories_filter: MemoriesFilter,
    organize: OrganizeState,
    sources: SourcesState,
    projects: ProjectsState,
    connect: ConnectState,
    lens: views::lens::Lens,
    profile: ProfileState,
    new_memory: NewMemoryState,
    history_modal: HistoryModalState,
    import_modal: ImportModalState,
    settings_open: bool,
    search_open: bool,
    search_query: String,
    copied_until: Option<Instant>,
    toasts: Vec<Toast>,
    last_frame: Instant,
    last_ram_check: Instant,
    cached_ram_mb: f64,
}

impl AionApp {
    fn new(cc: &eframe::CreationContext<'_>, vault: Vault) -> Self {
        let prefs = UserPrefs::load();
        let reduced_motion = prefs.reduced_motion || theme::system_reduced_motion();
        let app_theme = prefs.theme;
        theme::load_fonts(&cc.egui_ctx);
        theme::apply_theme(&cc.egui_ctx, app_theme);

        let (shared_path, starter_path) = Vault::detect_pair();
        let threads = Arc::new(sculpture::make_sculpture());
        let routes = cortex_wgpu::install(cc, &threads);
        accretion::install(cc);
        let snapshot = vault.snapshot();
        let source_threads: Vec<(String, String)> = sources::summaries(&vault)
            .into_iter()
            .map(|s| (s.id, s.title))
            .collect();
        let cortex = CortexState {
            palette: BrainPalette::from_key(&prefs.brain_palette),
            paused: prefs.paused,
            grouped: prefs.grouped,
            ..Default::default()
        };
        let placed = Arc::new(place_nodes(
            &threads,
            &snapshot.nodes,
            &source_threads,
            cortex.grouped,
        ));

        let ctx_clone = cc.egui_ctx.clone();
        let watcher = VaultWatcher::start(vault.root(), move || {
            ctx_clone.request_repaint();
        })
        .ok();

        Self {
            vault,
            shared_path,
            starter_path,
            snapshot,
            source_threads,
            watcher,
            threads,
            placed,
            prefs,
            app_theme,
            cortex,
            active_view: AppView::Home,
            activity_range: ActivityRange::Days7,
            hovered_bin: None,
            last_drag_pos: None,
            drawer: DrawerState::default(),
            explore: ExploreState::default(),
            memories_filter: MemoriesFilter::default(),
            organize: OrganizeState::default(),
            sources: SourcesState::default(),
            projects: ProjectsState::default(),
            connect: ConnectState::default(),
            lens: views::lens::Lens::new(routes, reduced_motion),
            profile: ProfileState::default(),
            new_memory: NewMemoryState::default(),
            history_modal: HistoryModalState::default(),
            import_modal: ImportModalState::default(),
            settings_open: false,
            search_open: false,
            search_query: String::new(),
            copied_until: None,
            toasts: Vec::new(),
            last_frame: Instant::now(),
            last_ram_check: Instant::now(),
            cached_ram_mb: memory_info::process_ram_mb(),
        }
    }

    fn home(&mut self) {
        if self.drawer.open && self.drawer.editing {
            self.push_toast("Finish editing first.", true);
            return;
        }
        self.drawer.open = false;
        self.lens.go_home();
        self.active_view = AppView::Home;
    }

    fn open_lens(&mut self) {
        if self.drawer.editing && self.drawer.open {
            self.push_toast("Finish editing before opening Context Lens.", true);
        } else {
            self.drawer.open = false;
            self.active_view = AppView::Lens;
        }
    }

    fn save_prefs(&mut self) {
        self.prefs.theme = self.app_theme;
        self.prefs.brain_palette = self.cortex.palette.key().to_string();
        self.prefs.paused = self.cortex.paused;
        self.prefs.grouped = self.cortex.grouped;
        self.prefs.save();
    }

    fn push_toast(&mut self, message: impl Into<String>, is_error: bool) {
        self.toasts.push(Toast {
            message: message.into(),
            is_error,
            created: Instant::now(),
        });
        if self.toasts.len() > 4 {
            let drain = self.toasts.len() - 4;
            self.toasts.drain(0..drain);
        }
    }

    fn reload_vault(&mut self) {
        self.snapshot = self.vault.snapshot();
        self.source_threads = sources::summaries(&self.vault)
            .into_iter()
            .map(|s| (s.id, s.title))
            .collect();
        self.rebuild_placed();
        self.organize.invalidate();
        self.lens.invalidate();
        self.sources.invalidate();
        self.projects.invalidate();
    }

    fn rebuild_placed(&mut self) {
        self.placed = Arc::new(place_nodes(
            &self.threads,
            &self.snapshot.nodes,
            &self.source_threads,
            self.cortex.grouped,
        ));
    }

    fn switch_to_path(&mut self, ctx: &egui::Context, folder: PathBuf) {
        if let Ok(new_vault) = Vault::detect(folder.clone(), Some(self.vault.assistant().into())) {
            Vault::save_preferred_vault(&folder);
            let ctx_clone = ctx.clone();
            self.watcher = VaultWatcher::start(new_vault.root(), move || {
                ctx_clone.request_repaint();
            })
            .ok();
            self.vault = new_vault;
            self.drawer = DrawerState::default();
            self.profile = ProfileState::default();
            self.lens.reset_vault();
            self.explore = ExploreState::default();
            self.sources = SourcesState::default();
            self.history_modal = HistoryModalState::default();
            self.cortex.highlighted_paths.clear();
            self.cortex.reset();
            self.reload_vault();
            self.push_toast(
                format!("Switched to {} vault.", self.snapshot.mode.label()),
                false,
            );
        }
    }

    fn switch_vault_folder(&mut self, ctx: &egui::Context) {
        if let Some(folder) = rfd::FileDialog::new()
            .set_title("Select your AI Memory or Aion starter vault folder")
            .pick_folder()
        {
            self.switch_to_path(ctx, folder);
        }
    }

    fn handle_paste(&mut self, text: &str) {
        let Some((author, candidate)) = automatic::parse_desktop_paste(text) else {
            return;
        };
        match automatic::capture(&self.vault, &candidate, Some(&author)) {
            Ok(res) => match res.status {
                CaptureStatus::Created => {
                    self.reload_vault();
                    self.push_toast(format!("Saved {author} fact: {}", candidate.title), false);
                }
                CaptureStatus::Updated => {
                    self.reload_vault();
                    self.push_toast(format!("Updated {author} fact: {}", candidate.title), false);
                }
                CaptureStatus::Duplicate => {
                    self.push_toast("Already saved (duplicate fact).", false);
                }
                CaptureStatus::Paused => {
                    self.push_toast("Smart Auto-Memory is paused. Enable it in Settings.", true);
                }
                CaptureStatus::Skipped => {
                    let reason = res.reason.unwrap_or_else(|| "filtered".into());
                    self.push_toast(format!("Skipped fact: {reason}"), true);
                }
                CaptureStatus::Review => {
                    let reason = res
                        .reason
                        .unwrap_or_else(|| "conflicts with existing note".into());
                    self.push_toast(format!("Needs review: {reason}"), true);
                }
            },
            Err(e) => self.push_toast(e.to_string(), true),
        }
    }
}

impl eframe::App for AionApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().min(0.08);
        self.last_frame = now;
        let pal = self.app_theme.palette();

        self.toasts
            .retain(|t| now.duration_since(t.created) < Duration::from_millis(3500));
        if self.copied_until.map(|t| now >= t).unwrap_or(false) {
            self.copied_until = None;
        }

        if let Some(ref watcher) = self.watcher {
            if watcher.take_dirty() {
                self.reload_vault();
            }
        }

        if self.settings_open && now.duration_since(self.last_ram_check) >= Duration::from_secs(1) {
            self.cached_ram_mb = memory_info::process_ram_mb();
            self.last_ram_check = now;
        }

        if !self.settings_open && self.active_view != AppView::Home {
            theme::star_field(
                &ctx.layer_painter(egui::LayerId::background()),
                ctx.screen_rect(),
                &pal,
                self.cortex.yaw,
                self.cortex.pitch,
            );
        }
        let mut modal_open = self.settings_open
            || self.search_open
            || self.new_memory.open
            || self.history_modal.open
            || self.import_modal.open;

        // Inspect the key event itself. Ctrl can already have been released by
        // the time the next frame is rendered, especially during map transitions.
        if !modal_open && ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::K)) {
            if matches!(self.active_view, AppView::Home | AppView::Lens) && !self.drawer.open {
                if self.active_view == AppView::Home {
                    self.lens.go_home();
                    self.open_lens();
                }
                self.lens.focus_search();
            } else {
                self.search_open = true;
                modal_open = true;
                self.search_query.clear();
            }
        }

        if !modal_open && !self.drawer.open {
            if self.active_view == AppView::Home
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::J))
            {
                self.lens.focus_question();
                self.open_lens();
            }
            if self.active_view != AppView::Home
                && (self.active_view != AppView::Lens || self.lens.can_leave())
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            {
                self.home();
            }
        }
        if !modal_open
            && !self.drawer.open
            && !ctx.wants_keyboard_input()
            && (matches!(self.active_view, AppView::Connect | AppView::Activity)
                || self.active_view == AppView::Home && self.lens.wants_paste())
        {
            let pasted: Vec<String> = ctx.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        egui::Event::Paste(s) => Some(s.clone()),
                        _ => None,
                    })
                    .collect()
            });
            for text in pasted {
                self.handle_paste(&text);
            }
        }

        if self.active_view == AppView::Activity && !modal_open && ctx.input(|i| i.focused) {
            self.cortex.step(dt);
        }

        if !matches!(self.active_view, AppView::Home | AppView::Activity) && !modal_open {
            if let Some(act) = show_topbar(
                ctx,
                &pal,
                self.active_view,
                self.snapshot.mode,
                self.copied_until.is_some(),
            ) {
                match act {
                    TopBarAction::Home => self.home(),
                    TopBarAction::OpenNewMemory => self.new_memory.open = true,
                    TopBarAction::OpenSettings => {
                        self.home();
                        if self.active_view == AppView::Home {
                            self.lens.settings();
                        }
                    }
                }
            }
        }

        if let Some(act) = show_drawer(ctx, &pal, &self.vault, &mut self.drawer) {
            match act {
                DrawerAction::OpenNote(path) => self.drawer.open_note(&self.vault, &path),
                DrawerAction::ShowOnMap(path) => {
                    self.active_view = AppView::Home;
                    self.drawer.open = false;
                    self.lens.show_paths([path].into_iter().collect());
                }
                DrawerAction::OpenHistory(path) => {
                    self.history_modal.open_for(&self.vault, &path);
                }
                DrawerAction::Saved => {
                    self.reload_vault();
                    self.push_toast("Note saved.", false);
                }
            }
        }

        if !self.settings_open {
            match self.active_view {
                AppView::Activity => {
                    if let Some(act) = show_home(
                        ctx,
                        &pal,
                        &self.snapshot,
                        &self.placed,
                        &mut self.cortex,
                        &mut self.activity_range,
                        &mut self.hovered_bin,
                        &mut self.last_drag_pos,
                        modal_open,
                    ) {
                        match act {
                            HomeAction::OpenNote(path) => self.drawer.open_note(&self.vault, &path),
                            HomeAction::OpenSource(id) => {
                                self.sources.open_thread(&self.vault, &id);
                                self.active_view = AppView::Sources;
                            }
                            HomeAction::Project(name) => {
                                self.projects.selected_project = name;
                                self.active_view = AppView::Projects;
                            }
                            HomeAction::ReturnHome => self.home(),
                            HomeAction::OpenExplore => self.active_view = AppView::Explore,
                            HomeAction::OpenNewMemory => self.new_memory.open = true,
                            HomeAction::OpenTools => {
                                self.home();
                                self.lens.settings();
                            }
                            HomeAction::ToggleGrouping => {
                                self.rebuild_placed();
                                self.save_prefs();
                            }
                            HomeAction::Browse { kind, assistant } => {
                                self.memories_filter = Default::default();
                                self.memories_filter.kind = kind;
                                self.memories_filter.assistant = assistant;
                                self.active_view = AppView::Memories;
                            }
                        }
                    }
                }
                AppView::Explore => {
                    if let Some(act) =
                        show_explore(ctx, &pal, &self.vault, &self.snapshot, &mut self.explore)
                    {
                        match act {
                            ExploreAction::OpenNote(path) => {
                                self.drawer.open_note(&self.vault, &path)
                            }
                            ExploreAction::OpenSource(id) => {
                                self.sources.open_thread(&self.vault, &id);
                                self.active_view = AppView::Sources;
                            }
                            ExploreAction::ShowOnMap(path) => {
                                self.active_view = AppView::Home;
                                self.lens.show_paths([path].into_iter().collect());
                            }
                        }
                    }
                }
                AppView::Memories => {
                    if let Some(act) =
                        show_memories(ctx, &pal, &self.snapshot, &mut self.memories_filter)
                    {
                        match act {
                            MemoriesAction::OpenNote(path) => {
                                self.drawer.open_note(&self.vault, &path)
                            }
                            MemoriesAction::ShowOnMap(path) => {
                                self.active_view = AppView::Home;
                                self.lens.show_paths([path].into_iter().collect());
                            }
                        }
                    }
                }
                AppView::Organize => {
                    if let Some(act) = show_organize(
                        ctx,
                        &pal,
                        &self.vault,
                        &self.snapshot,
                        &mut self.prefs.tag_rules,
                        &mut self.organize,
                    ) {
                        match act {
                            OrganizeAction::ReviewContext(name) => {
                                self.open_lens();
                                if self.active_view == AppView::Lens {
                                    self.lens.project(name);
                                }
                            }
                            OrganizeAction::OpenNote(path) => {
                                self.drawer.open_note(&self.vault, &path)
                            }
                            OrganizeAction::HighlightPaths(paths) => {
                                self.lens.show_paths(paths.into_iter().collect());
                                self.active_view = AppView::Home;
                            }
                            OrganizeAction::Synced(report) => {
                                self.push_toast(
                                    format!(
                                        "Aion Projects/: {} updated, {} unchanged, {} preserved.",
                                        report.updated, report.unchanged, report.preserved_manual
                                    ),
                                    false,
                                );
                            }
                            OrganizeAction::RulesChanged => {
                                self.prefs.save();
                                self.push_toast("Tag rules saved.", false);
                            }
                            OrganizeAction::Toast(msg, is_err) => self.push_toast(msg, is_err),
                        }
                    }
                }
                AppView::Sources => {
                    if let Some(act) = show_sources(ctx, &pal, &self.vault, &mut self.sources) {
                        match act {
                            SourcesAction::ArchiveChanged(msg) => {
                                self.reload_vault();
                                self.push_toast(msg, false);
                            }
                            SourcesAction::SaveExcerptAsMemory(snippet) => {
                                self.new_memory.open = true;
                                self.new_memory.content = snippet;
                            }
                            SourcesAction::Error(err) => self.push_toast(err, true),
                        }
                    }
                }
                AppView::Projects => {
                    if let Some(act) =
                        show_projects(ctx, &pal, &self.vault, &self.snapshot, &mut self.projects)
                    {
                        match act {
                            ProjectsAction::ReviewContext(name) => {
                                self.open_lens();
                                if self.active_view == AppView::Lens {
                                    self.lens.project(name);
                                }
                            }
                            ProjectsAction::OpenNote(path) => {
                                self.drawer.open_note(&self.vault, &path)
                            }
                            ProjectsAction::AddProjectNote(proj) => {
                                self.new_memory.open = true;
                                self.new_memory.project = proj;
                            }
                            ProjectsAction::Toast(msg, is_err) => self.push_toast(msg, is_err),
                        }
                    }
                }
                AppView::Profile => {
                    show_profile(ctx, &pal, &self.vault, &self.snapshot, &mut self.profile);
                }
                AppView::Home | AppView::Lens => {
                    use views::lens::Action;
                    self.lens.block_input(modal_open || self.drawer.open);
                    self.lens.brain_preferences(&self.cortex);
                    let action = if self.active_view == AppView::Home {
                        self.lens.canvas(
                            ctx,
                            &pal,
                            &self.vault,
                            &self.snapshot,
                            &self.placed,
                            modal_open || self.drawer.open,
                        )
                    } else {
                        self.lens.show(
                            ctx,
                            &pal,
                            &self.vault,
                            &self.snapshot,
                            &self.placed,
                            modal_open || self.drawer.open,
                        )
                    };
                    match action {
                        Some(Action::Navigate(view)) => self.active_view = view,
                        Some(Action::New) => self.new_memory.open = true,
                        Some(Action::Import) => {
                            self.import_modal = ImportModalState {
                                open: true,
                                ..Default::default()
                            }
                        }
                        Some(Action::History) => {
                            if let Some(first) = self.snapshot.summaries.first() {
                                self.history_modal.open_for(&self.vault, &first.path);
                            } else {
                                self.history_modal.open = true;
                            }
                        }
                        Some(Action::Reduced(value)) => {
                            self.prefs.reduced_motion = value;
                            self.save_prefs();
                        }
                        Some(Action::Settings) => {
                            self.settings_open = true;
                        }
                        Some(Action::Original(path)) => {
                            self.active_view = AppView::Memories;
                            self.drawer.open_note(&self.vault, &path);
                        }
                        Some(Action::Copied) => {
                            self.copied_until = Some(now + Duration::from_secs(2));
                            self.push_toast("Reviewed context copied.", false);
                        }
                        Some(Action::Changed) => {
                            self.reload_vault();
                            self.push_toast(
                                "Memories changed. Review the updated selection before copying.",
                                true,
                            );
                        }
                        None => {}
                    }
                }
                AppView::Connect => {
                    if let Some(act) = show_connect(ctx, &pal, &self.vault, &mut self.connect) {
                        match act {
                            ConnectAction::OpenLens => self.open_lens(),
                            ConnectAction::Copied(msg) => self.push_toast(msg, false),
                        }
                    }
                }
            }
        }
        if let Some(path) = show_new_memory_modal(ctx, &pal, &self.vault, &mut self.new_memory) {
            self.reload_vault();
            self.drawer.open_note(&self.vault, &path);
            self.push_toast("Memory saved.", false);
        }

        if let Some(act) = show_preferences(
            ctx,
            &pal,
            &mut self.settings_open,
            &self.vault,
            &self.snapshot,
            self.shared_path.is_some(),
            self.starter_path.is_some(),
            self.app_theme,
            &mut self.cortex,
            self.cached_ram_mb,
        ) {
            match act {
                SettingsAction::SwitchVaultMode(mode) => {
                    let target = match mode {
                        VaultMode::Shared => self.shared_path.clone(),
                        VaultMode::Starter => self.starter_path.clone(),
                    };
                    if let Some(p) = target {
                        self.switch_to_path(ctx, p);
                    }
                }
                SettingsAction::ChooseVaultFolder => self.switch_vault_folder(ctx),
                SettingsAction::ChangeTheme(t) => {
                    self.app_theme = t;
                    theme::apply_theme(ctx, t);
                    self.save_prefs();
                }
                SettingsAction::ToggleGrouping => {
                    self.rebuild_placed();
                    self.save_prefs();
                }
                SettingsAction::PrefsChanged => self.save_prefs(),
                SettingsAction::Toast(msg, is_err) => self.push_toast(msg, is_err),
            }
        }

        if let Some(act) = show_history_modal(
            ctx,
            &pal,
            &self.vault,
            &self.snapshot,
            &mut self.history_modal,
        ) {
            match act {
                HistoryModalAction::Restored(path) => {
                    self.reload_vault();
                    self.drawer.open_note(&self.vault, &path);
                    self.push_toast("Restored previous version.", false);
                }
                HistoryModalAction::Cleared => self.push_toast("Note history cleared.", false),
                HistoryModalAction::Error(err) => self.push_toast(err, true),
            }
        }

        if let Some(act) = show_import_modal(ctx, &pal, &self.vault, &mut self.import_modal) {
            match act {
                ImportModalAction::Saved(msg) => {
                    self.reload_vault();
                    self.push_toast(msg, false);
                }
                ImportModalAction::Error(err) => self.push_toast(err, true),
            }
        }

        if let Some(path) = show_search_palette(
            ctx,
            &pal,
            &mut self.search_open,
            &mut self.search_query,
            &self.snapshot,
        ) {
            self.drawer.open_note(&self.vault, &path);
        }

        if !self.toasts.is_empty() {
            egui::Area::new(egui::Id::new("aion_toasts"))
                .anchor(Align2::RIGHT_BOTTOM, egui::vec2(-20.0, -148.0))
                .show(ctx, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    for toast in &self.toasts {
                        let color = if toast.is_error {
                            theme::DANGER
                        } else {
                            pal.accent
                        };
                        Frame::new()
                            .fill(pal.map_bg)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(14, 9))
                            .show(ui, |ui| {
                                ui.label(RichText::new(&toast.message).size(12.5).color(color));
                            });
                    }
                });
        }

        if self.active_view == AppView::Activity && ctx.input(|i| i.focused) {
            let minimized = ctx.input(|i| i.viewport().minimized == Some(true));
            if !modal_open && self.cortex.is_settling() {
                ctx.request_repaint();
            } else if !modal_open
                && !self.cortex.paused
                && !minimized
                && self.cortex.hovered_node.is_none()
            {
                ctx.request_repaint_after(Duration::from_millis(25));
            }
        }
        if !self.toasts.is_empty() || self.copied_until.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }
}
