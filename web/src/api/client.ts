import type {
  CaptureResult,
  ContextPackResponse,
  McpConfigsResponse,
  MemoryKind,
  MemoryNode,
  MemoryNote,
  MemorySummaryItem,
  OverviewItem,
  SaveMemoryPayload,
  VaultMode,
  VaultStatus,
  VersionList,
} from '../types';

export class ApiError extends Error {
  status: number;
  detail: string;

  constructor(status: number, detail: string) {
    super(detail);
    this.status = status;
    this.detail = detail;
  }
}

export async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(path, {
    ...init,
    headers: {
      'Content-Type': 'application/json',
      ...(init?.headers ?? {}),
    },
  });

  if (!response.ok) {
    let detail = `Request failed (${response.status})`;
    try {
      const payload = (await response.json()) as { detail?: string; error?: string; message?: string };
      detail = payload.detail || payload.error || payload.message || detail;
    } catch {
      const text = await response.text().catch(() => '');
      if (text.trim()) detail = text.trim();
    }
    throw new ApiError(response.status, detail);
  }

  return (await response.json()) as T;
}

export interface MemoryQuery {
  q?: string;
  type?: MemoryKind | '';
  tag?: string;
  assistant?: string;
  limit?: number;
}

export const api = {
  getStatus(): Promise<VaultStatus> {
    return request<VaultStatus>('/api/status');
  },

  switchVault(mode: VaultMode): Promise<VaultStatus> {
    return request<VaultStatus>('/api/vault/switch', {
      method: 'POST',
      body: JSON.stringify({ mode }),
    });
  },

  setAutoMemory(enabled: boolean): Promise<VaultStatus> {
    return request<VaultStatus>('/api/auto-memory', {
      method: 'PUT',
      body: JSON.stringify({ enabled }),
    });
  },

  captureDesktopFact(body: string): Promise<CaptureResult> {
    return request<CaptureResult>('/api/desktop/capture', { method: 'POST', body });
  },

  setHistory(enabled: boolean) {
    return request<{ enabled: boolean }>('/api/desktop/history/settings', {
      method: 'POST', body: JSON.stringify({ enabled }),
    });
  },

  listVersions(path: string) {
    return request<VersionList>('/api/desktop/history', {
      method: 'POST', body: JSON.stringify({ action: 'list', path }),
    });
  },

  readVersion(path: string, revision: string) {
    return request<{ revision: string; markdown: string }>('/api/desktop/history', {
      method: 'POST', body: JSON.stringify({ action: 'read', path, revision }),
    });
  },

  changeVersions(command: { path: string; expected: string } &
    ({ action: 'restore'; revision: string } | { action: 'forget' })) {
    return request<unknown>('/api/desktop/history', {
      method: 'POST', body: JSON.stringify(command),
    });
  },

  getWorkspaceMemories() {
    return request<{ items: MemorySummaryItem[]; nodes: MemoryNode[]; auto_memory: boolean }>(
      '/api/memories?limit=80&include_nodes=1',
    );
  },

  getMemories(params: MemoryQuery = {}): Promise<{ items: MemorySummaryItem[] }> {
    const search = new URLSearchParams();
    search.set('q', params.q ?? '');
    search.set('type', params.type ?? '');
    search.set('tag', params.tag ?? '');
    search.set('assistant', params.assistant ?? '');
    search.set('limit', String(params.limit ?? 50));
    return request<{ items: MemorySummaryItem[] }>(`/api/memories?${search.toString()}`);
  },

  getMemoryNote(path: string): Promise<MemoryNote> {
    const search = new URLSearchParams({ path });
    return request<MemoryNote>(`/api/memories/note?${search.toString()}`);
  },

  saveMemory(payload: SaveMemoryPayload): Promise<MemoryNote> {
    return request<MemoryNote>('/api/memories', {
      method: 'POST',
      body: JSON.stringify(payload),
    });
  },

  getOverviews(): Promise<{ items: OverviewItem[] }> {
    return request<{ items: OverviewItem[] }>('/api/overviews');
  },

  updateOverview(name: string, content: string): Promise<OverviewItem> {
    return request<OverviewItem>(`/api/overviews/${encodeURIComponent(name)}`, {
      method: 'PUT',
      body: JSON.stringify({ content }),
    });
  },

  getContextPack(): Promise<ContextPackResponse> {
    return request<ContextPackResponse>('/api/context-pack');
  },

  getMcpConfigs(): Promise<McpConfigsResponse> {
    return request<McpConfigsResponse>('/api/mcp-configs');
  },
};
