pub mod automatic;
pub mod connect;
pub mod embeddings;
pub mod graph;
pub mod history;
pub mod lens;
pub mod imports;
pub mod mcp;
pub mod notes;
pub mod organize;
pub mod sources;
pub mod team;
pub mod vault;
pub mod watcher;

pub use automatic::{CaptureResult, CaptureStatus};
pub use connect::{compile_context_pack, desktop_paste_instructions, mcp_config_json, ContextPack};
pub use graph::{memory_nodes, related_memories, related_with_suggestions, RelatedLinks, RelatedSuggestion, RelatedWithSuggestions};
pub use notes::{
    Hit, Importance, Kind, MemoryError, MemoryNode, Metadata, Note, PassageHit, Summary,
    VaultCounts, VaultMode, VaultSnapshot,
};
pub use organize::{compute_insights, sync_project_files, MemoryInsights, ProjectBrief, SyncReport};
pub use vault::{AskOrder, AskResponse, AskSourceHit, Vault, ASSISTANTS, OVERVIEWS, WRITERS};
pub use watcher::VaultWatcher;
