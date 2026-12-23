import { useCallback, useEffect, useRef, useState } from 'react';
import {
  BookOpen,
  Check,
  Clipboard,
  Clock3,
  Code2,
  FileSearch,
  FileText,
  Folder,
  Hash,
  Lightbulb,
  RefreshCw,
  Search,
  SlidersHorizontal,
} from 'lucide-react';
import { request } from '../api/client';
import { OrganizeReview, OrganizeRules } from './OrganizeReview';
import '../styles/organize.css';
import { Layouts, type ToolData, type RunTool } from './OrganizerTools';
import { EvidenceView } from './EvidenceView';

type OpenNote = (path: string, line?: number, turn?: string) => void;
interface Note {
  path: string;
  title: string;
  modified: string;
  author: string | null;
  project: string;
  folder: string;
  tags: string[];
  applied: number[];
  age: number;
  stale: string | null;
  quote: number | null;
}
interface Page {
  title: string;
  count: number;
  sections: { label: string; refs: number[] }[];
}
interface Quote {
  text: string;
  truncated: boolean;
  line: number;
  index: number;
}
interface Labels {
  folder: string;
  tags: string[];
}
interface Rule extends Labels {
  field: 'contains' | 'project' | 'similar' | 'tag';
  match: string;
  automatic: boolean;
}
export interface OrganizerSettings {
  model: 'rules' | 'tfidf' | 'potion';
  days: number;
  rules: Rule[];
}
type Section = 'projects' | 'topics' | 'folders' | 'ideas';
type Tab = Section | 'evidence' | 'review' | 'rules';
type Outcome = 'accept' | 'reject' | 'current';
interface Change extends Labels {
  id: string;
  index: number;
}
export type Organizer = ToolData &
  Record<Section, Page[]> & {
    expected: string;
    settings: OrganizerSettings;
    available: boolean;
    notes: Note[];
    quotes: Quote[];
    suggestions: (Change & { reason: string; source: number | null })[];
    history: (Change & { day: string; outcome: Outcome })[];
  };

const tabs = [
  ['projects', 'Project docs', FileText],
  ['topics', 'Topic hubs', Hash],
  ['folders', 'Folders', Folder],
  ['ideas', 'Ideas & beliefs', Lightbulb],
  ['evidence', 'Evidence', FileSearch],
  ['review', 'Review', Check],
  ['rules', 'Rules & model', SlidersHorizontal],
] as const;
const empty: Record<Section, string> = {
  projects: 'Add a project name to a memory or use a project/name tag to start a document.',
  topics: 'Add a tag or mention a subject in several notes to start a topic hub.',
  folders: 'Save a note to start grouping your memories into virtual folders.',
  ideas:
    'Record an idea or belief with an “Idea” or “Belief” tag, or write “I believe…” or “What if…” on its own line.',
};

function markdown(page: Page, data: Organizer) {
  // Escape Markdown in excerpts, including image embeds, when copied into an editor.
  const escape = (s: string) => s.replace(/\n/g, ' ').replace(/([\\\[\]*_<>!#~\x60|])/g, '\\$1');
  const lines = ['# ' + escape(page.title)];
  for (const section of page.sections) {
    lines.push('', '## ' + section.label);
    for (const ref of section.refs) {
      const q = data.quotes[ref],
        n = data.notes[q.index];
      const source = '[[' + n.path.replace(/\.md$/, '') + '|' + n.title + ']]';
      lines.push(
        '',
        '- ' +
          escape(q.text) +
          (q.truncated ? '…' : '') +
          ' — ' +
          source +
          ', line ' +
          q.line +
          ' (' +
          n.modified +
          (n.stale ? ', review due' : '') +
          ')',
      );
    }
  }
  return lines.join('\n');
}

function Article({
  page,
  data,
  section,
  open,
}: {
  page: Page;
  data: Organizer;
  section: Section;
  open: OpenNote;
}) {
  const [raw, setRaw] = useState(false);
  const [copied, setCopied] = useState('');
  const output = raw ? markdown(page, data) : '';
  async function copy() {
    try {
      await navigator.clipboard.writeText(output);
      setCopied('Copied');
    } catch {
      setCopied('Select the text and copy it manually.');
    }
  }
  return (
    <article className="org-reader" aria-label={page.title} tabIndex={0}>
      <header className="org-heading">
        <div>
          <h2>{page.title}</h2>
          <div className="org-muted">
            {page.count} source {page.count === 1 ? 'note' : 'notes'}
          </div>
        </div>
        <div className="org-actions">
          {raw && (
            <button className="btn" onClick={() => void copy()}>
              <Clipboard size={14} />
              Copy
            </button>
          )}
          <button
            className="btn btn-ghost"
            aria-pressed={raw}
            onClick={() => {
              setRaw(!raw);
              setCopied('');
            }}
          >
            {raw ? <BookOpen size={14} /> : <Code2 size={14} />}
            {raw ? 'Read' : 'Markdown'}
          </button>
        </div>
      </header>
      {raw ? (
        <>
          <span role="status" className="org-muted">
            {copied}
          </span>
          <pre tabIndex={0}>{output}</pre>
        </>
      ) : (
        <>
          {section === 'ideas' && (
            <p className="org-muted">
              These lines come directly from notes. Check the source and author before attributing a view.
            </p>
          )}
          {section === 'folders' && (
            <p className="org-muted">Virtual folders leave the original files in place.</p>
          )}
          {page.sections.map((group) => (
            <div key={group.label} className="org-chapter">
              <h3>{group.label}</h3>
              {group.refs.map((ref) => {
                const quote = data.quotes[ref],
                  note = data.notes[quote.index];
                const heading = quote.text.match(/^\*\*([^*]{1,40})\*\*\s*/);
                return (
                  <div key={ref} className="org-passage">
                    <div className="org-quote">
                      {heading && <strong>{heading[1]} </strong>}
                      {quote.text.slice(heading?.[0].length ?? 0)}
                      {quote.truncated ? '…' : ''}
                    </div>
                    <div className="org-cite">
                      <button type="button" title={note.path} onClick={() => open(note.path, quote.line)}>
                        {note.title} <span>L{quote.line}</span>
                      </button>
                      {note.author && <span>{note.author}</span>}
                      <time>{note.modified}</time>
                      {note.stale && (
                        <span className="org-warn">
                          <Clock3 size={12} /> Review due
                        </span>
                      )}
                    </div>
                    {section === 'folders' && (
                      <div className="org-tags">
                        {note.tags.map((t) => (
                          <span key={t}>#{t}</span>
                        ))}
                        {!!note.applied.length && <small>Applied rules {note.applied.join(', ')}</small>}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          ))}
        </>
      )}
    </article>
  );
}

function Library({ section, data, open }: { section: Section; data: Organizer; open: OpenNote }) {
  const [selected, setSelected] = useState('');
  const [filter, setFilter] = useState('');
  const pages = data[section].filter((p) => p.title.toLowerCase().includes(filter.trim().toLowerCase()));
  const current = pages.find((p) => p.title === selected) ?? pages[0];
  if (!data[section].length) return <div className="org-empty">{empty[section]}</div>;
  const name = tabs.find(([id]) => id === section)?.[1];
  return (
    <div className="org-library">
      <aside className="org-index" aria-label={name}>
        <div className="search-input-wrap">
          <Search className="search-input-icon" size={14} />
          <input
            type="search"
            className="input input-with-icon"
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
            aria-label={'Filter ' + name}
            placeholder={'Filter ' + name?.toLowerCase()}
          />
        </div>
        <select
          className="select"
          aria-label={name}
          value={current?.title ?? ''}
          onChange={(e) => setSelected(e.target.value)}
        >
          {pages.map((p) => (
            <option key={p.title} value={p.title}>
              {p.title} ({p.count})
            </option>
          ))}
        </select>
        <div className="org-items">
          {pages.map((p) => (
            <button key={p.title} onClick={() => setSelected(p.title)} aria-pressed={current === p}>
              {p.title}
              <span>{p.count}</span>
            </button>
          ))}
        </div>
      </aside>
      {current ? (
        <Article key={current.title} page={current} data={data} section={section} open={open} />
      ) : (
        <div className="org-empty">No matches. Try a shorter name.</div>
      )}
    </div>
  );
}

export function OrganizeView({ onOpenNote, onChange }: { onOpenNote: OpenNote; onChange: () => void }) {
  const [revision, setRevision] = useState(0);
  const [layouts, setLayouts] = useState(false);
  const [tab, setTab] = useState<Tab>('projects');
  const [data, setData] = useState<Organizer>();
  const [busy, setBusy] = useState(true);
  const [message, setMessage] = useState('');
  const [error, setError] = useState('');
  const active = useRef<AbortController>();
  const firstRead = useRef(true);
  const call = useCallback(async (action = 'view', body: object = {}, success = '', quiet = false) => {
    if (active.current && quiet) return;
    active.current?.abort();
    const controller = new AbortController();
    active.current = controller;
    if (!quiet) {
      setBusy(true);
      setMessage('');
    }
    try {
      const next = await request<Organizer>('/api/organize/' + action, {
        method: 'POST',
        headers: { 'X-Aion-Local': '1' },
        body: JSON.stringify(body),
        signal: controller.signal,
      });
      if (controller.signal.aborted) return;
      if (firstRead.current && !next.projects.length && next.folders.length) {
        setTab(next.topics.length ? 'topics' : 'folders');
      }
      firstRead.current = false;
      setData(next);
      if (!quiet) setMessage(success);
      setError('');
    } catch (err) {
      if (!controller.signal.aborted)
        setError(err instanceof Error ? err.message : 'Could not load organization.');
    } finally {
      if (active.current === controller) {
        setBusy(false);
        active.current = undefined;
      }
    }
  }, []);
  useEffect(() => {
    void call();
    return () => {
      active.current?.abort();
      active.current = undefined;
    };
  }, [call]);
  useEffect(() => {
    if (tab === 'rules' || tab === 'review' || tab === 'evidence') return;
    const refresh = window.setInterval(() => {
      if (document.visibilityState === 'visible') void call('view', {}, '', true);
    }, 45000);
    return () => window.clearInterval(refresh);
  }, [call, tab]);
  const count = data ? data.suggestions.length + data.notes.filter((n) => n.stale).length : 0;
  const switchTab = (id: Tab) => {
    setLayouts(false);
    setTab(id);
    setMessage('');
  };
  const run: RunTool = (operation, success) => {
    if (data && !busy) void call('tools', { expected: data.expected, ...operation }, success);
  };
  const title = (id: Tab, label: string) => (id === 'review' && count ? label + ' (' + count + ')' : label);
  return (
    <section className="organizer" aria-label="Organize">
      <header className="view-header">
        <div>
          <h1 className="view-title">Organize</h1>
          <p className="view-subtitle">Living documents and virtual folders from your Aion notes.</p>
        </div>
        <div className="org-actions">
          <span role="status" className="org-muted">
            {busy ? 'Updating…' : message}
          </span>
          <button
            className="btn btn-ghost"
            disabled={busy}
            onClick={() =>
              tab === 'evidence' ? setRevision((v) => v + 1) : void call('view', {}, 'Up to date')
            }
          >
            <RefreshCw size={14} />
            Refresh
          </button>
        </div>
      </header>
      {error && (
        <p className="org-error" role="alert">
          {error}
        </p>
      )}
      {data && (
        <>
          <nav aria-label="Organization sections" className="org-tabs">
            {tabs.map(([id, label, Icon]) => (
              <button key={id} aria-pressed={tab === id} onClick={() => switchTab(id)}>
                <Icon size={15} />
                {title(id, label)}
              </button>
            ))}
            <select
              aria-label="Organization section"
              className="select"
              value={tab}
              onChange={(e) => switchTab(e.target.value as Tab)}
            >
              {tabs.map(([id, label]) => (
                <option key={id} value={id}>
                  {title(id, label)}
                </option>
              ))}
            </select>
          </nav>
          {!data.available && (
            <p className="org-warn" role="status">
              Potion is unavailable. Similarity rules and model suggestions are paused. Choose TF-IDF under
              Rules &amp; model.
            </p>
          )}
          <div className="panel org-panel" aria-busy={busy}>
            {tab === 'folders' && (
              <nav aria-label="Folder tools" className="org-filters">
                <button aria-pressed={!layouts} onClick={() => setLayouts(false)}>
                  Browse
                </button>
                <button aria-pressed={layouts} onClick={() => setLayouts(true)}>
                  Layouts &amp; merge
                </button>
              </nav>
            )}
            {tab === 'folders' && layouts ? (
              <Layouts data={data} busy={busy} run={run} />
            ) : tab === 'evidence' ? (
              <EvidenceView
                key={revision}
                open={onOpenNote}
                onChange={() => {
                  onChange();
                  void call('view', {}, '', true);
                }}
              />
            ) : tab === 'review' ? (
              <OrganizeReview
                run={run}
                data={data}
                busy={busy}
                open={onOpenNote}
                decide={(id, outcome) =>
                  void call(
                    'decision',
                    { expected: data.expected, id, outcome },
                    outcome === 'undo' ? 'Change undone' : 'Saved to review history',
                  )
                }
              />
            ) : tab === 'rules' ? (
              <OrganizeRules
                key={JSON.stringify(data.settings)}
                settings={data.settings}
                busy={busy}
                save={(settings) =>
                  void call('settings', { expected: data.expected, settings }, 'Rules saved')
                }
              />
            ) : (
              <Library key={tab} section={tab} data={data} open={onOpenNote} />
            )}
          </div>
        </>
      )}
      {!data && busy && <div className="panel org-empty">Reading notes in this vault…</div>}
    </section>
  );
}
