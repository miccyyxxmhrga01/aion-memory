import { CornerDownLeft, LocateFixed, Search } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { api } from '../api/client';
import type { MemoryNode, MemorySummaryItem } from '../types';
import { formatSnippet } from '../utils/markdown';

interface SearchPaletteProps {
  open: boolean;
  initialItems: MemorySummaryItem[];
  nodes: MemoryNode[];
  onLocate: (path: string) => void;
  onClose: () => void;
  onSelectNote: (path: string) => void;
}

export function SearchPalette({
  open,
  initialItems,
  nodes,
  onLocate,
  onClose,
  onSelectNote,
}: SearchPaletteProps) {
  const [query, setQuery] = useState('');
  const [results, setResults] = useState<MemorySummaryItem[]>(initialItems);
  const [selectedIndex, setSelectedIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  // Instant open/close (zero animation per Emil's 100+/day rule)
  useEffect(() => {
    if (!open) return;
    setQuery('');
    setResults(initialItems.slice(0, 14));
    setSelectedIndex(0);
    inputRef.current?.focus();
  }, [open, initialItems]);

  useEffect(() => {
    if (!open) return;
    const trimmed = query.trim();
    if (!trimmed) {
      setResults(initialItems.slice(0, 14));
      setSelectedIndex(0);
      return;
    }

    let cancelled = false;
    const timer = window.setTimeout(() => {
      api
        .getMemories({ q: trimmed, limit: 20 })
        .then((res) => {
          if (!cancelled) {
            setResults(res.items);
            setSelectedIndex(0);
          }
        })
        .catch(() => {
          if (!cancelled) {
            const qLower = trimmed.toLowerCase();
            setResults(
              initialItems.filter(
                (item) =>
                  (item.display_title || item.title).toLowerCase().includes(qLower) ||
                  item.snippet.toLowerCase().includes(qLower),
              ),
            );
            setSelectedIndex(0);
          }
        });
    }, 90);

    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [open, query, initialItems]);

  if (!open) return null;
  const paths = new Set(nodes.map(node => node.path));

  const handleKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      onClose();
      return;
    }
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      setSelectedIndex((prev) => (results.length > 0 ? (prev + 1) % results.length : 0));
      return;
    }
    if (e.key === 'ArrowUp') {
      e.preventDefault();
      setSelectedIndex((prev) =>
        results.length > 0 ? (prev - 1 + results.length) % results.length : 0,
      );
      return;
    }
    if (e.key === 'Enter' && e.target === inputRef.current && results[selectedIndex]) {
      e.preventDefault();
      const path = results[selectedIndex].path;
      if (e.shiftKey && paths.has(path)) onLocate(path);
      else onSelectNote(path);
      onClose();
    }
  };

  return (
    <div
      className="palette-backdrop"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
      onKeyDown={handleKeyDown}
    >
      <div className="palette-box" role="dialog" aria-modal="true" aria-label="Search memories">
        <div className="palette-input-row">
          <Search size={16} color="#67eef5" />
          <input
            ref={inputRef}
            className="palette-input"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Jump to any memory, session, or rule..."
          />
          <span className="kbd-chip">ESC</span>
        </div>

        <div className="palette-results">
          {results.length === 0 ? (
            <div className="empty-state" style={{ padding: '20px 12px' }}>
              No matching memories found.
            </div>
          ) : (
            results.map((item, idx) => {
              const selected = idx === selectedIndex;
              return (
                <div
                  key={item.path}
                  className={`palette-item ${selected ? 'selected' : ''}`}
                  onMouseEnter={() => setSelectedIndex(idx)}
                >
                  <button type="button" className="palette-open"
                    onClick={() => { onSelectNote(item.path); onClose(); }}>
                    <div className="memory-row-main">
                      <div className="memory-row-top">
                        <span className="memory-row-title">
                          {item.display_title || item.title}
                        </span>
                        <span className={`kind-pill ${item.metadata.type}`}>
                          {item.metadata.type}
                        </span>
                        {item.assistant && (
                          <span className="assistant-pill">{item.assistant}</span>
                        )}
                      </div>
                      <div className="memory-row-snippet">
                        {formatSnippet(item.snippet, item.display_title || item.title) || item.path}
                      </div>
                    </div>
                    {selected && <CornerDownLeft size={14} color="#67eef5" />}
                  </button>
                  {paths.has(item.path) && (
                    <button type="button" className="palette-locate"
                      title="Show on map (Shift+Enter)"
                      aria-label={`Show ${item.display_title || item.title} on map`}
                      onClick={() => { onLocate(item.path); onClose(); }}>
                      <LocateFixed size={16} /><span>Show on map</span>
                    </button>
                  )}
                </div>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
}
