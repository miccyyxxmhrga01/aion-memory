import { useLayoutEffect, useRef, useState } from 'react';
import { ChevronLeft, ChevronRight, Star } from 'lucide-react';
import type { MemorySummaryItem } from '../types';
import { formatRelativeTime, formatSnippet } from '../utils/markdown';

interface NoteListProps {
  items: MemorySummaryItem[];
  searching?: boolean;
  onOpenNote: (path: string) => void;
}

// Measure after filters and headers wrap. Anchor the page to a note index so
// changing the number of rows per page doesn't send the reader back to page 1.
export function NoteList({ items, searching, onOpenNote }: NoteListProps) {
  const body = useRef<HTMLDivElement>(null);
  const [pageSize, setPageSize] = useState(1);
  const [anchor, setAnchor] = useState(0);
  useLayoutEffect(() => {
    const rows = body.current;
    if (!rows) return;
    const measure = () => {
      const rowHeight = rows.firstElementChild?.getBoundingClientRect().height;
      if (rowHeight) setPageSize(Math.max(1, Math.floor(rows.clientHeight / rowHeight)));
    };
    const resize = new ResizeObserver(measure);
    resize.observe(rows);
    measure();
    return () => resize.disconnect();
  }, []);
  const pages = Math.ceil(items.length / pageSize);
  const page = Math.min(pages - 1, Math.floor(anchor / pageSize));
  const start = page * pageSize;
  const end = Math.min(items.length, start + pageSize);

  return (
    <div className="note-list panel">
      <div className="note-list-head" aria-hidden="true">
        <span>Memory</span><span>Type</span><span>Assistant</span><span>Updated</span>
      </div>
      <div ref={body} className="note-list-body">
        {items.slice(start, end).map((item) => {
          const title = item.display_title || item.title;
          const high = item.metadata.importance === 'high';
          const time = formatRelativeTime(item.mtime);
          return (
            <button key={item.path} type="button" className="note-entry"
              onClick={() => onOpenNote(item.path)} title={title}>
              <span className="note-subject">
                <strong>
                  {high && <Star aria-label="High importance" size={12} fill="currentColor" />}
                  {title}
                </strong>
                {searching ? <span>{formatSnippet(item.snippet, title)}</span> : (
                  <span className="note-details">
                    <span>{item.project || item.path.split('/')[0]}</span>
                    {item.metadata.tags.filter((tag) => tag.toLowerCase() !== item.project?.toLowerCase())
                      .slice(0, 3).map((tag) => <span key={tag}>#{tag}</span>)}
                    <span className="compact-byline">
                      {item.assistant || item.project}<span>{item.assistant || item.project ? ' · ' : ''}{time}</span>
                    </span>
                  </span>
                )}
              </span>
              <span className={`kind-pill ${item.metadata.type}`}>
                {item.metadata.type === 'episodic' ? 'Session' : item.metadata.type}
              </span>
              <span className="note-author">{item.assistant ?? '—'}</span>
              <time dateTime={item.mtime}>{time}</time>
            </button>
          );
        })}
      </div>
      <nav className="note-pager" aria-label="Memory pages">
        <span aria-live="polite">{start + 1}–{end} of {items.length}</span>
        {pages > 1 && <>
          <button aria-label="Previous page" className="bar-icon" disabled={page === 0}
            onClick={() => setAnchor(start - pageSize)}><ChevronLeft size={16} /></button>
          <span>Page {page + 1} of {pages}</span>
          <button aria-label="Next page" className="bar-icon" disabled={page + 1 >= pages}
            onClick={() => setAnchor(start + pageSize)}><ChevronRight size={16} /></button>
        </>}
      </nav>
    </div>
  );
}
