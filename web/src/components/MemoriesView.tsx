import { Search, X } from 'lucide-react';
import type { MemoryKind, MemorySummaryItem } from '../types';
import { NoteList } from './NoteList';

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
  { value: 'episodic', label: 'Sessions' },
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
          <h1 className="view-title">Memories</h1>
          <p className="view-subtitle">
            Search preferences, projects and session handoffs.
          </p>
        </div>
        {loading && <span role="status" className="panel-meta">Searching…</span>}
      </div>

      <div className="filter-bar">
        <div className="search-input-wrap">
          <Search size={15} className="search-input-icon" />
          <input
            type="search"
            className="input input-with-icon"
            aria-label="Search notes" placeholder="Search notes"
            value={query}
            onChange={(e) => onQueryChange(e.target.value)}
          />
        </div>

        <select className="select kind-select" aria-label="Filter by memory type" value={typeFilter}
          onChange={(event) => onTypeChange(event.target.value as MemoryKind | '')}>
          {KIND_OPTIONS.map((opt) => <option key={opt.value} value={opt.value}>{opt.label}</option>)}
        </select>
        <div className="filter-pill-group" role="group" aria-label="Filter by memory type">
          {KIND_OPTIONS.map((opt) => (
            <button
              key={opt.value || 'all'}
              type="button"
              className={`filter-pill ${typeFilter === opt.value ? 'active' : ''}`}
              aria-pressed={typeFilter === opt.value}
              onClick={() => onTypeChange(opt.value)}
            >
              {opt.label}
            </button>
          ))}
        </div>

        <select
          className="select"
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
            className="btn btn-ghost" aria-label="Reset filters" title="Reset filters"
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
        <NoteList items={items} onOpenNote={onOpenNote} searching={Boolean(query.trim())}
          key={JSON.stringify([query, typeFilter, tagFilter, assistantFilter])} />
      )}
    </section>
  );
}
