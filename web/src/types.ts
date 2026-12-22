export type VaultMode = 'shared' | 'standalone';

export type MemoryKind = 'core' | 'entity' | 'episodic';

export type Importance = 'high' | 'medium' | 'low';

export type AppView = 'home' | 'memories' | 'profile' | 'projects' | 'connect' | 'explore' | 'organize' | 'sources';

export interface VaultCounts {
  total: number;
  core: number;
  entity: number;
  episodic: number;
  high_priority: number;
  active_projects: number;
}

export interface VaultStatus {
  mode: VaultMode;
  vault_path: string;
  available_modes: VaultMode[];
  auto_memory: boolean;
  desktop: boolean;
  history_enabled?: boolean;
  desktop_capture?: boolean;
  assistants: string[];
  counts: VaultCounts;
  overviews: string[];
}

export interface VersionList {
  enabled: boolean;
  expected?: string;
  versions: { revision: string; saved_at: string; bytes: number }[];
}

export interface MemoryMetadata {
  id: string;
  type: MemoryKind;
  created: string;
  updated: string;
  importance: Importance;
  tags: string[];
}

export interface CaptureResult {
  status: 'paused' | 'skipped' | 'duplicate' | 'review' | 'created';
  reason: string | null;
}

export interface MemoryNode {
  path: string;
  title: string;
  links: string[];
}

export interface MemorySummaryItem {
  path: string;
  title: string;
  display_title: string;
  metadata: MemoryMetadata;
  assistant: string | null;
  updated_by: string | null;
  project: string | null;
  score: number | null;
  snippet: string;
  mtime: string;
}

export interface MemoryNote {
  path: string;
  title: string;
  display_title: string;
  metadata: MemoryMetadata;
  content: string;
  markdown: string;
  is_overview: boolean;
  assistant: string | null;
  updated_by: string | null;
  project: string | null;
}

export interface SaveMemoryPayload {
  title: string;
  content: string;
  type: MemoryKind;
  importance: Importance;
  tags: string[];
  links: string[];
  project: string | null;
  assistant: string | null;
}

export interface OverviewItem {
  name: string;
  title: string;
  content: string;
  updated: string;
}

export interface ContextPackSection {
  name?: string;
  title?: string;
  char_count?: number;
  token_estimate?: number;
}

export interface ContextPackResponse {
  markdown: string;
  char_count: number;
  token_estimate: number;
  sections: Array<string | ContextPackSection> | Record<string, unknown>;
  updated_at: string;
}

export interface McpConfigsResponse {
  vault_path: string;
  mode: VaultMode;
  configs: Record<string, unknown>;
}

export interface ToastItem {
  id: string;
  message: string;
  tone: 'info' | 'success' | 'error';
  leaving?: boolean;
}
