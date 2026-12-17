import { Search, X } from 'lucide-react';
import type { MemoryKind, MemorySummaryItem } from '../types';
import { formatRelativeTime, formatSnippet } from '../utils/markdown';

interface MemoriesViewProps {
  items: MemorySummaryItem[];
  loading: boolean;
  query: string;
  typeFilter: MemoryKind | '';
  tagFilter: string;
  assistantFilter: string;
  availableTags: string[];
  availableAssistants: string[];
  onQueryChange: (q: string) => void;
  onTypeChange: (type: MemoryKind | '') => void;
  onTagChange: (tag: string) => void;
  onAssistantChange: (assistant: string) => void;
  onOpenNote: (path: string) => void;
}

const KIND_OPTIONS: Array<{ value: MemoryKind | ''; label: string }> = [
  { value: '', label: 'All Types' },
  { value: 'core', label: 'Core' },
  { value: 'entity', label: 'Entity' },
  { value: 'episodic', label: 'Episodic' },
];

export function MemoriesView({
  items,
  loading,
  query,
  typeFilter,
  tagFilter,
  assistantFilter,
  availableTags,
  availableAssistants,
  onQueryChange,
  onTypeChange,
  onTagChange,
  onAssistantChange,
  onOpenNote,
}: MemoriesViewProps) {
  const hasFilters = Boolean(query || typeFilter || tagFilter || assistantFilter);

  return (
    <section aria-label="Memory Explorer">
      <div className="view-header">
        <div>
          <h1 className="view-title">Memories Explorer</h1>
          <p className="view-subtitle">
            Search and filter persistent core rules, entity specs, and session handoffs.
          </p>
        </div>
        <span className="panel-meta">
          {loading ? 'Searching...' : `${items.length} matching notes`}
        </span>
      </div>

      <div className="filter-bar">
        <div className="search-input-wrap">
          <Search size={15} className="search-input-icon" />
          <input
            type="search"
            className="input input-with-icon"
            placeholder="Filter by title, snippet, or topic..."
            value={query}
            onChange={(e) => onQueryChange(e.target.value)}
          />
        </div>

        <div className="filter-pill-group" role="group" aria-label="Filter by memory type">
          {KIND_OPTIONS.map((opt) => (
            <button
              key={opt.value || 'all'}
              type="button"
              className={`filter-pill ${typeFilter === opt.value ? 'active' : ''}`}
              onClick={() => onTypeChange(opt.value)}
            >
              {opt.label}
            </button>
          ))}
        </div>

        <select
          className="select"
          style={{ width: 'auto', minWidth: 140 }}
          value={assistantFilter}
          onChange={(e) => onAssistantChange(e.target.value)}
          aria-label="Filter by assistant"
        >
          <option value="">All Assistants</option>
          {availableAssistants.map((a) => (
            <option key={a} value={a}>
              {a}
            </option>
          ))}
        </select>

        <select
          className="select"
          style={{ width: 'auto', minWidth: 140 }}
          value={tagFilter}
          onChange={(e) => onTagChange(e.target.value)}
          aria-label="Filter by tag"
        >
          <option value="">All Tags</option>
          {availableTags.map((tag) => (
            <option key={tag} value={tag}>
              #{tag}
            </option>
          ))}
        </select>

        {hasFilters && (
          <button
            type="button"
            className="btn btn-ghost"
            onClick={() => {
              onQueryChange('');
              onTypeChange('');
              onTagChange('');
              onAssistantChange('');
            }}
          >
            <X size={14} />
            <span>Reset</span>
          </button>
        )}
      </div>

      {items.length === 0 ? (
        <div className="panel empty-state">
          {loading ? 'Loading memories...' : 'No memories matched the active filters.'}
        </div>
      ) : (
        <div className="cards-grid">
          {items.map((item, idx) => (
            <button
              key={item.path}
              type="button"
              className="memory-card"
              style={{ ['--stagger' as string]: Math.min(idx, 14) }}
              onClick={() => onOpenNote(item.path)}
            >
              <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                <div className="memory-row-top">
                  <span className={`kind-pill ${item.metadata.type}`}>
                    {item.metadata.type}
                  </span>
                  {item.assistant && (
                    <span className="assistant-pill">{item.assistant}</span>
                  )}
                  {item.metadata.importance === 'high' && (
                    <span className="importance-pill high">high</span>
                  )}
                </div>
                <h3 className="memory-card-title">{item.display_title || item.title}</h3>
                <p className="memory-card-snippet">
                  {formatSnippet(item.snippet, item.display_title || item.title) || item.path}
                </p>
              </div>

              <div>
                {item.metadata.tags.length > 0 && (
                  <div className="lobe-pill-row" style={{ marginBottom: 10 }}>
                    {item.metadata.tags.slice(0, 4).map((tag) => (
                      <span key={tag} className="tag-chip">
                        #{tag}
                      </span>
                    ))}
                  </div>
                )}
                <div className="memory-card-foot">
                  <span>{item.project || item.path.split('/')[0]}</span>
                  <span>{formatRelativeTime(item.metadata.updated || item.mtime)}</span>
                </div>
              </div>
            </button>
          ))}
        </div>
      )}
    </section>
  );
}
