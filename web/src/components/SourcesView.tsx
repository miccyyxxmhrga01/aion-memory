import { useCallback, useEffect, useRef, useState, type FormEvent, type ReactNode } from 'react';
import {
  ChevronLeft,
  ChevronRight,
  CornerUpLeft,
  FileText,
  FolderSync,
  GitBranch,
  Globe,
  Link2,
  MessageSquare,
  RefreshCw,
  Search,
  Trash2,
} from 'lucide-react';
import { request } from '../api/client';
import '../styles/sources.css';

type Batch = { id: string; label: string; kind: string; path: string; count: number };
type Thread = { id: string; title: string; source: string; created: string; count: number };
type Index = { batches: Batch[]; excluded: Thread[]; sources: string[] };
type Hit = Thread & { snippet: string; turn: string; role: string; sent: string };
type Turn = {
  role: string;
  text: string;
  sent: string;
  author: string;
  turn: string;
  parent: string | null;
  pos: number;
};
type Page = Thread & { offset: number; turns: Turn[] };
type Selection = { id: string; turn?: string; line?: number; offset?: number };
type Result = { id?: string; changed?: number; skipped?: number };
type Props = {
  initialId?: string;
  initialTurn?: string;
  initialLine?: number;
  active: boolean;
  onChange: () => void;
  capture?: ReactNode;
};

function local<T>(action: string, body: object = {}) {
  return request<T>(`/api/sources/${action}`, {
    method: 'POST',
    headers: { 'X-Aion-Local': '1' },
    body: JSON.stringify(body),
  });
}

function date(value: string) {
  if (!/^\d{4}-\d\d-\d\dT/.test(value)) return value;
  return new Date(value).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' });
}

const roles: Record<string, string> = {
  user: 'Human',
  assistant: 'AI',
  document: 'Document',
  other: 'Other',
};
const methods = [
  { key: 'file', name: 'File or export', icon: FileText },
  { key: 'folder', name: 'Watch folder', icon: FolderSync },
  { key: 'git', name: 'Git history', icon: GitBranch },
  { key: 'online', name: 'Online service', icon: Globe },
];

function AddSource({
  submit,
  busy,
}: {
  submit: (method: string, data: object) => Promise<void>;
  busy: boolean;
}) {
  const [method, setMethod] = useState('file');
  const [provider, setProvider] = useState('Notion');
  const [error, setError] = useState('');
  const [reading, setReading] = useState(false);
  const readwise = provider === 'Readwise';

  async function add(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    const data = new FormData(form);
    setError('');
    if (method === 'file') {
      const file = data.get('file') as File;
      if (!file.size || file.size > 23 * 1024 * 1024) {
        setError('Select a nonempty file up to 23 MiB.');
        return;
      }
      setReading(true);
      const reader = new FileReader();
      reader.onload = () => {
        setReading(false);
        void submit('file', { name: file.name, content: String(reader.result).split(',')[1] });
      };
      reader.onerror = () => {
        setError('File unavailable. Choose the file again.');
        setReading(false);
      };
      reader.readAsDataURL(file);
    } else {
      if (method === 'online') (form.elements.namedItem('token') as HTMLInputElement).value = '';
      await submit(method, Object.fromEntries(data));
    }
  }
  return (
    <div className="panel src-add">
      <div className="src-methods">
        {methods.map(({ key, name, icon: Icon }) => (
          <button
            type="button"
            key={key}
            disabled={busy || reading}
            aria-pressed={method === key}
            onClick={() => {
              setMethod(key);
              setError('');
            }}
          >
            <Icon size={17} />
            {name}
          </button>
        ))}
      </div>
      <form key={method} onSubmit={add} autoComplete="off">
        {method === 'file' && (
          <>
            <h2>Import a file or conversation</h2>
            <p>Choose text, Markdown, PDF, DOCX, a PNG or JPEG for local OCR, or a chat export.</p>
            <input
              aria-label="File to archive"
              className="input"
              type="file"
              name="file"
              required
              accept=".txt,.md,.pdf,.docx,.json,.csv,.jpg,.jpeg,.png"
            />
            <p>
              ChatGPT, Claude, Gemini, Telegram and Discord JSON, Discord CSV and WhatsApp TXT are supported.
              Files can be up to 23 MiB, or 4 MiB for PDF and DOCX.
            </p>
          </>
        )}
        {(method === 'folder' || method === 'git') && (
          <>
            <h2>{method === 'folder' ? 'Watch a local folder' : 'Import a repository'}</h2>
            <p>
              {method === 'folder'
                ? 'Aion archives supported files in this folder and its subfolders, including images and chat exports. It checks for changes every 30 seconds while the dashboard is open. Removed files stay in the archive.'
                : 'Choose a trusted repository outside the vault. Aion reads the latest 2,000 commits on HEAD with authors, messages, dates and changed paths.'}
            </p>
            <label>
              Full local folder path
              <input className="input" name="path" required placeholder="C:\Projects\Field notes" />
            </label>
          </>
        )}
        {method === 'online' && (
          <>
            <h2>Import from a service</h2>
            <label>
              Service
              <select
                className="select"
                name="source"
                value={provider}
                onChange={(e) => setProvider(e.target.value)}
              >
                {['Notion', 'Google Docs', 'Readwise'].map((name) => (
                  <option key={name}>{name}</option>
                ))}
              </select>
            </label>
            <label>
              {readwise
                ? 'Book IDs separated by commas (blank imports all highlights)'
                : provider === 'Notion'
                  ? 'Page ID'
                  : 'Document ID'}
              <input className="input" name="target" required={!readwise} key={provider} />
            </label>
            <label>
              {readwise
                ? 'Readwise access token'
                : provider === 'Notion'
                  ? 'Integration token'
                  : 'OAuth access token'}
              <input
                key={provider}
                className="input"
                type="password"
                required
                name="token"
                autoComplete="off"
              />
            </label>
            <p>
              {provider === 'Notion'
                ? 'Share the page with your read-only Notion integration first.'
                : readwise
                  ? 'Use a token from readwise.io/access_token.'
                  : 'Enable the Docs API and grant documents.readonly access.'}{' '}
              Aion sends the token to {provider} for this import and does not save it.
            </p>
          </>
        )}
        {error && <p role="alert">{error}</p>}
        <button className="btn btn-primary" disabled={busy || reading}>
          {busy || reading ? 'Importing…' : method === 'folder' ? 'Start watching' : 'Import to archive'}
        </button>
      </form>
    </div>
  );
}

function Pager({ offset, more, change }: { offset: number; more: boolean; change: (n: number) => void }) {
  if (!offset && !more) return null;
  return (
    <div className="src-pager">
      <button className="btn" disabled={!offset} onClick={() => change(offset - 50)}>
        <ChevronLeft size={14} />
        Previous
      </button>
      <span>Page {1 + offset / 50}</span>
      <button className="btn" disabled={!more} onClick={() => change(offset + 50)}>
        Next
        <ChevronRight size={14} />
      </button>
    </div>
  );
}

export function SourcesView({ initialId, initialTurn, initialLine, active, onChange, capture }: Props) {
  const [tab, setTab] = useState('Archive');
  const [index, setIndex] = useState<Index>({ batches: [], excluded: [], sources: [] });
  const [filters, setFilters] = useState({ query: '', role: '', source: '', offset: 0 });
  const [hits, setHits] = useState<Hit[]>([]);
  const [selected, select] = useState<Selection>();
  const [page, setPage] = useState<Page>();
  const [revision, refresh] = useState(0);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [busy, setBusy] = useState(false);
  const changed = useRef(onChange);
  changed.current = onChange;
  const update = useCallback(() => {
    refresh((n) => n + 1);
    changed.current();
  }, []);
  const fail = useCallback(
    (e: unknown) => setError(e instanceof Error ? e.message : 'Source unavailable.'),
    [],
  );

  useEffect(() => {
    if (!active) return;
    refresh((n) => n + 1);
    if (initialId) {
      setFilters({ query: '', role: '', source: '', offset: 0 });
      setNotice('');
      setError('');
      setTab('Archive');
      select({ id: initialId, turn: initialTurn, line: initialLine });
    }
  }, [active, initialId, initialTurn, initialLine]);

  useEffect(() => {
    let stopped = false;
    void local<Index>('list')
      .then((data) => {
        if (!stopped) setIndex(data);
      })
      .catch(fail);
    return () => {
      stopped = true;
    };
  }, [revision, tab, fail]);

  useEffect(() => {
    const folders = index.batches.filter((b) => b.kind === 'folder');
    if (!folders.length) return;
    let polling = false;
    const timer = window.setInterval(async () => {
      if (polling) return;
      polling = true;
      let added = 0;
      for (const folder of folders) {
        try {
          const res = await local<Result>('poll', { id: folder.id });
          added += res.changed || 0;
          if (res.skipped) setError(`${res.skipped} files could not be read in ${folder.label}.`);
        } catch (e) {
          fail(e);
        }
      }
      polling = false;
      if (added) update();
    }, 30000);
    return () => window.clearInterval(timer);
  }, [index, fail, update]);

  useEffect(() => {
    if (!active || tab !== 'Archive') return;
    let stopped = false;
    const timer = setTimeout(() => {
      local<Hit[]>('search', filters)
        .then((list) => {
          if (stopped) return;
          setHits(list);
          select((current) => current ?? (list[0] && { id: list[0].id, turn: list[0].turn }));
        })
        .catch(fail);
    }, 160);
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, [filters, revision, active, tab, fail]);

  useEffect(() => {
    if (!selected || !active || tab !== 'Archive') {
      setPage(undefined);
      return;
    }
    let stopped = false;
    const { line, ...request } = selected;
    void local<Page>('read', request)
      .then((result) => {
        if (stopped) return;
        setPage(result);
        requestAnimationFrame(() => {
          const target = document.getElementById('src-' + (selected.turn || result.turns[0]?.turn));
          if (stopped || !target) return;
          const anchor = (line && target.querySelector('mark')) || target;
          const scroller = target.parentElement!;
          scroller.scrollTop += anchor.getBoundingClientRect().top - scroller.getBoundingClientRect().top - 16;
        });
      })
      .catch((e) => {
        if (!stopped) {
          setPage(undefined);
          fail(e);
        }
      });
    return () => {
      stopped = true;
    };
  }, [selected, revision, active, tab, fail]);

  if (!active) return null;

  function filter(next: Partial<typeof filters>) {
    setFilters({ ...filters, offset: 0, ...next });
    select(undefined);
    setNotice('');
    setError('');
  }

  async function submit(action: string, body: object) {
    setError('');
    setNotice('');
    setBusy(true);
    try {
      const result = await local<Result>(action, body);
      if (action === 'remove' || action === 'exclude') select(undefined);
      if (result.changed !== undefined) {
        filter({ query: '', role: '', source: '' });
        select(result.id ? { id: result.id } : undefined);
        setNotice(
          `${result.changed} imported.` +
            (result.skipped ? ` ${result.skipped} unreadable files skipped.` : ''),
        );
        setTab('Archive');
      }
      update();
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
    }
  }

  async function copy(turn: string) {
    try {
      const url = new URL(window.location.origin + window.location.pathname);
      url.hash = `sources/${page!.id}/${turn}`;
      await navigator.clipboard.writeText(url.href);
      setNotice('Link copied.');
    } catch {
      setError('Clipboard unavailable. Open the message link and copy it from the address bar.');
    }
  }

  return (
    <section className="sources" aria-label="Sources">
      <div className="view-header">
        <div>
          <h1 className="view-title">Sources</h1>
          <p className="view-subtitle">
            Search conversations and files stored locally, separate from shared notes.
          </p>
        </div>
        <nav aria-label="Source tools" className="src-tabs">
          {['Archive', 'Add source', ...(capture ? ['Live capture'] : []), 'Manage'].map((name) => (
            <button
              key={name}
              className={'btn ' + (tab === name ? 'btn-primary' : 'btn-ghost')}
              aria-pressed={tab === name}
              onClick={() => {
                setTab(name);
                setError('');
                setNotice('');
              }}
            >
              {name}
            </button>
          ))}
        </nav>
      </div>
      {error && <p role="alert">{error}</p>}
      {notice && <p role="status">{notice}</p>}
      {tab === 'Add source' && <AddSource submit={submit} busy={busy} />}
      {tab === 'Live capture' && capture}
      {tab === 'Manage' && (
        <div className="panel src-manage">
          <h2>Imports and watched folders</h2>
          <p>
            Removing an import clears its archive, including exclusions, and stops watching its folder.
            Original files stay in place.
          </p>
          {!index.batches.length && <p>No sources attached.</p>}
          {index.batches.map((b) => (
            <div key={b.id}>
              <span>
                {b.path || b.label}
                <small>
                  {b.kind} · {b.count} archived or excluded
                </small>
              </span>
              {b.kind === 'folder' && (
                <button className="btn" disabled={busy} onClick={() => submit('poll', { id: b.id })}>
                  Check now
                </button>
              )}
              <button
                className="btn"
                disabled={busy}
                onClick={() => {
                  if (window.confirm('Remove this entire import, its archive and exclusions?'))
                    void submit('remove', { id: b.id });
                }}
              >
                <Trash2 size={14} />
                Remove
              </button>
            </div>
          ))}
          {!!index.excluded.length && (
            <>
              <h2>Excluded conversations and files</h2>
              <p>Allowing a source again permits future capture. Deleted text stays deleted.</p>
              {index.excluded.map((t) => (
                <div key={t.id}>
                  <span>
                    {t.source} · {date(t.created)}
                    <small>{t.id.slice(0, 8)}</small>
                  </span>
                  <button className="btn" disabled={busy} onClick={() => submit('allow', { id: t.id })}>
                    Allow again
                  </button>
                </div>
              ))}
            </>
          )}
        </div>
      )}
      {tab === 'Archive' && (
        <>
          <div className="src-filter">
            <div className="search-input-wrap">
              <Search size={15} className="search-input-icon" />
              <input
                className="input input-with-icon"
                type="search"
                placeholder="Search text, speakers and dates"
                aria-label="Search sources"
                value={filters.query}
                onChange={(e) => filter({ query: e.target.value })}
              />
            </div>
            <select
              aria-label="Speaker"
              className="select"
              value={filters.role}
              onChange={(e) => filter({ role: e.target.value })}
            >
              <option value="">All speakers</option>
              {Object.entries(roles).map(([key, name]) => (
                <option key={key} value={key}>
                  {name}
                </option>
              ))}
            </select>
            <select
              aria-label="Source"
              className="select"
              value={filters.source}
              onChange={(e) => filter({ source: e.target.value })}
            >
              <option value="">All sources</option>
              {index.sources.map((name) => (
                <option key={name}>{name}</option>
              ))}
            </select>
            <button
              aria-label="Refresh archive"
              className="btn btn-icon"
              onClick={() => refresh((n) => n + 1)}
            >
              <RefreshCw size={14} />
            </button>
          </div>
          {!hits.length && !page ? (
            <div className="panel src-empty">
              <MessageSquare size={30} />
              <h2>
                {index.sources.length
                  ? 'No matches in this archive'
                  : 'Bring a conversation or file into Aion'}
              </h2>
              {index.sources.length ? (
                <button className="btn" onClick={() => filter({ query: '', source: '', role: '' })}>
                  Clear filters
                </button>
              ) : (
                <button className="btn btn-primary" onClick={() => setTab('Add source')}>
                  Add source
                </button>
              )}
            </div>
          ) : (
            <div className="panel src-browser">
              <aside>
                {hits.slice(0, 50).map((hit) => (
                  <button
                    key={hit.id + hit.turn}
                    className="src-hit"
                    aria-pressed={selected?.id === hit.id && (!selected.turn || selected.turn === hit.turn)}
                    onClick={() => select({ id: hit.id, turn: hit.turn })}
                  >
                    <small>
                      {hit.source} · {roles[hit.role]} · {date(hit.sent || hit.created)}
                    </small>
                    <strong>{hit.title}</strong>
                    <span>{hit.snippet}</span>
                  </button>
                ))}
                <Pager
                  offset={filters.offset}
                  more={hits.length > 50}
                  change={(offset) => filter({ offset })}
                />
              </aside>
              {page && (
                <article>
                  <header>
                    <div>
                      <small>
                        {page.source} · {date(page.created)}
                      </small>
                      <h2>{page.title}</h2>
                    </div>
                    <button
                      className="btn"
                      disabled={busy}
                      onClick={() => {
                        if (window.confirm('Erase this item and exclude future updates from this source?'))
                          void submit('exclude', { id: page.id });
                      }}
                    >
                      Exclude
                    </button>
                  </header>
                  <div className="src-turns">
                    {page.turns.map((t) => (
                      <div
                        key={t.pos}
                        id={'src-' + t.turn}
                        data-role={t.role}
                        className={selected?.turn === t.turn ? 'src-match' : ''}
                      >
                        <div className="src-speaker">
                          <strong>
                            {roles[t.role]}
                            {t.author && ' · ' + t.author}
                          </strong>
                          <small>{date(t.sent)}</small>
                          {t.parent && (
                            <a
                              href={`#sources/${page.id}/${t.parent}`}
                              onClick={() => select({ id: page.id, turn: t.parent! })}
                            >
                              <CornerUpLeft size={13} />
                              Parent
                            </a>
                          )}
                          <button
                            title="Copy link to this turn"
                            aria-label="Copy link to this turn"
                            onClick={() => copy(t.turn)}
                          >
                            <Link2 size={15} />
                          </button>
                        </div>
                        <div className="src-text">
                          {selected?.turn === t.turn && selected.line
                            ? t.text.split(/\r\n|\r|\n/).map((line, i) => (
                                <span key={i}>{i > 0 && '\n'}{i + 1 === selected.line ? <mark>{line}</mark> : line}</span>
                              ))
                            : t.text}
                        </div>
                      </div>
                    ))}
                  </div>
                  <Pager
                    offset={page.offset}
                    more={page.count > page.offset + 50}
                    change={(offset) => select({ id: page.id, offset })}
                  />
                </article>
              )}
            </div>
          )}
        </>
      )}
    </section>
  );
}
