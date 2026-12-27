use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use notify::{Config, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

/// Event-driven filesystem watcher. Sets a dirty flag only when Markdown files change,
/// eliminating idle polling timers.
pub struct VaultWatcher {
    _watcher: RecommendedWatcher,
    dirty: Arc<AtomicBool>,
}

impl VaultWatcher {
    pub fn start<F>(root: &Path, on_change: F) -> notify::Result<Self>
    where
        F: Fn() + Send + Sync + 'static,
    {
        let dirty = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&dirty);
        let mut watcher = RecommendedWatcher::new(
            move |res: notify::Result<notify::Event>| {
                let Ok(event) = res else {
                    return;
                };
                match event.kind {
                    EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_) => {
                        let touches_md = event.paths.iter().any(|p| {
                            p.extension().and_then(|e| e.to_str()) == Some("md")
                        });
                        if touches_md {
                            flag.store(true, Ordering::Release);
                            on_change();
                        }
                    }
                    _ => {}
                }
            },
            Config::default(),
        )?;
        watcher.watch(root, RecursiveMode::Recursive)?;
        Ok(Self {
            _watcher: watcher,
            dirty,
        })
    }

    pub fn take_dirty(&self) -> bool {
        self.dirty.swap(false, Ordering::AcqRel)
    }
}
