import { useEffect, useState } from 'react';
import { ArrowUpRight, Check, ChevronLeft, ChevronRight, Undo2 } from 'lucide-react';
import { post, type Citation } from './exploration';
import '../styles/evidence.css';

type Item = {
  id: string;
  kind: 'new' | 'update';
  title: string;
  category: string;
  text: string;
  target: { path: string; title: string; line: number; before: string } | null;
  refs: Citation[];
};
type Review = {
  items: Item[];
  enabled: boolean;
  total: number;
  history: { id: string; action: 'dismiss' | 'accept'; path: string; line: number; reviewed: string }[];
};
type Props = { open: (path: string, line?: number, turn?: string) => void; onChange: () => void };
type Decision = {
  action: 'accept' | 'undo' | 'dismiss';
  id: string;
  approved?: boolean;
  text?: string;
  title?: string;
  project?: string;
};
const endpoint = 'explore/evidence';
const message = (error: unknown) => (error instanceof Error ? error.message : 'Unable to review evidence.');

export function EvidenceView({ open, onChange }: Props) {
  const [review, setReview] = useState<Review>();
  const [index, setIndex] = useState(0);
  const [offset, setOffset] = useState(0);
  const [revision, setRevision] = useState(0);
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState<{ text: string; path?: string }>();
  const selected = review?.items[index];
  useEffect(() => {
    const ctrl = new AbortController();
    setBusy(true);
    setError('');
    post<Review>(endpoint, { action: 'view', offset }, ctrl.signal)
      .then((data) => {
        if (ctrl.signal.aborted) return;
        if (!data.items.length && offset > 0) {
          setOffset(Math.max(0, offset - 30));
          return;
        }
        setReview(data);
        setIndex((i) => Math.max(0, Math.min(i, data.items.length - 1)));
        setBusy(false);
      })
      .catch((e) => {
        if (!ctrl.signal.aborted) {
          setError(message(e));
          setBusy(false);
        }
      });
    return () => ctrl.abort();
  }, [revision, offset]);

  const decide = async (body: Decision) => {
    if (busy) return;
    setBusy(true);
    setError('');
    setNotice(undefined);
    try {
      const { path } = await post<{ path?: string }>(endpoint, body);
      setNotice({
        text:
          body.action === 'dismiss'
            ? 'Suggestion dismissed.'
            : body.action === 'accept'
              ? 'Memory saved.'
              : 'Review undone.',
        path,
      });
      setRevision((v) => v + 1);
      onChange();
    } catch (e) {
      setError(message(e));
      setBusy(false);
    }
  };

  return (
    <div className="org-scroll evidence" aria-busy={busy}>
      <header className="org-heading">
        <h2>Memory suggestions{review ? ' · ' + review.total : ''}</h2>
        {busy && <span role="status">Checking evidence…</span>}
        {notice && (
          <span role="status">
            {notice.text} {notice.path && <button onClick={() => open(notice.path!)}>Open memory</button>}
          </span>
        )}
      </header>
      {error && (
        <p className="org-error" role="alert">
          {error}
        </p>
      )}
      {review &&
        (selected ? (
          <div className="evidence-grid">
            <aside className="org-items">
              {review.items.map((v, i) => (
                <button
                  key={v.id}
                  disabled={busy}
                  aria-pressed={i === index}
                  onClick={() => {
                    setIndex(i);
                    setError('');
                  }}
                >
                  <span>
                    <small>
                      {v.target ? 'Update' : 'New'} · {v.category}
                    </small>
                    {v.target?.title ?? v.title}
                  </span>
                </button>
              ))}
              {review.total > 30 && (
                <div className="evidence-pages">
                  <button
                    disabled={busy || offset === 0}
                    aria-label="Previous suggestions"
                    onClick={() => {
                      setIndex(0);
                      setOffset(offset - 30);
                    }}
                  >
                    <ChevronLeft size={16} />
                  </button>
                  {offset + 1}–{offset + review.items.length}
                  <button
                    disabled={busy || offset + 30 >= review.total}
                    aria-label="More suggestions"
                    onClick={() => {
                      setIndex(0);
                      setOffset(offset + 30);
                    }}
                  >
                    <ChevronRight size={16} />
                  </button>
                </div>
              )}
            </aside>
            <Proposal
              key={selected.id}
              item={selected}
              enabled={review.enabled}
              open={open}
              busy={busy}
              decide={decide}
            />
          </div>
        ) : (
          <p>
            No pending suggestions. Aion checks saved notes, imported documents and your archived messages for
            preferences, decisions and corrections.
          </p>
        ))}
      {!!review?.history.length && (
        <details>
          <summary>Recent reviews · {review.history.length}</summary>
          {review.history.map((v) => (
            <div className="evidence-log" key={v.id}>
              <span>
                {v.reviewed.slice(0, 10)} ·{' '}
                {v.action === 'accept'
                  ? 'Updated ' + v.path.split('/').pop() + ' · line ' + v.line
                  : 'Dismissed suggestion'}
              </span>
              <button
                className="btn btn-ghost"
                disabled={busy}
                onClick={() => void decide({ action: 'undo', id: v.id })}
              >
                <Undo2 size={14} />
                Undo
              </button>
            </div>
          ))}
        </details>
      )}
    </div>
  );
}

function Proposal({
  item,
  enabled,
  busy,
  open,
  decide,
}: {
  item: Item;
  enabled: boolean;
  busy: boolean;
  open: Props['open'];
  decide: (body: Decision) => void;
}) {
  const [text, setText] = useState(item.text);
  const [title, setTitle] = useState(item.title);
  const [project, setProject] = useState('');
  const target = item.target;
  const paused = !target && !enabled;
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        decide({
          action: 'accept',
          id: item.id,
          approved: true,
          text: text.trim(),
          ...(target ? {} : { title: title.trim(), project: project.trim() }),
        });
      }}
    >
      {target ? (
        <>
          <button type="button" className="evidence-open" onClick={() => open(target.path, target.line)}>
            {target.title} · line {target.line}
            <ArrowUpRight size={14} />
          </button>
          <p className="evidence-before">{target.before}</p>
        </>
      ) : (
        <div className="evidence-fields">
          <label>
            Title
            <input
              required
              className="input"
              maxLength={80}
              value={title}
              onChange={(e) => setTitle(e.target.value)}
            />
          </label>
          <label>
            Project (optional)
            <input
              className="input"
              maxLength={80}
              value={project}
              onChange={(e) => setProject(e.target.value)}
            />
          </label>
        </div>
      )}
      <label>
        {target ? 'Proposed replacement' : 'New memory'}
        <textarea
          className="textarea"
          rows={3}
          required
          minLength={14}
          maxLength={400}
          value={text}
          onChange={(e) => setText(e.target.value)}
        />
      </label>
      <div>
        <h3>Supporting passages</h3>
        {item.refs.map((ref, i) => (
          <button
            className="evidence-ref"
            type="button"
            key={i}
            onClick={() => open(ref.path, ref.line, ref.turn)}
          >
            <b>
              {ref.title} <ArrowUpRight size={14} />
            </b>
            <small>
              {[ref.role, 'Line ' + ref.line, ref.basis, ref.date?.slice(0, 10)].filter(Boolean).join(' · ')}
            </small>
            {ref.excerpt}
          </button>
        ))}
      </div>
      {paused && <p>Enable Smart Auto-Memory to create a memory from this source.</p>}
      <div className="org-actions">
        <button
          type="submit"
          className="btn btn-primary"
          disabled={
            busy || paused || !title.trim() || text.trim().length < 14 || text.trim() === target?.before
          }
        >
          <Check size={15} />
          {target ? 'Approve update' : 'Save memory'}
        </button>
        <button
          type="button"
          className="btn btn-ghost"
          disabled={busy}
          onClick={() => decide({ action: 'dismiss', id: item.id })}
        >
          Dismiss
        </button>
      </div>
    </form>
  );
}
