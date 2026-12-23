import { useState } from 'react';
import type { Organizer } from './OrganizeView';

type Rating = { index: number | null; tag: string; correct: boolean | null };
type Run = {
  id: string;
  saved: string;
  model: string;
  config: string;
  covered: number;
  total: number;
  correct: number;
  judged: number;
  ratings: Rating[];
  suggested: string[];
};
type Change = { index: number; folder: string };
type Tree = { id: string; saved: string; name: string; count: number; missing: number; changes: Change[] };
export type ToolData = { runs: Run[]; trees: Tree[] };
export type RunTool = (operation: object, success: string) => void;
type Props = { data: Organizer; busy: boolean; run: RunTool };
const percent = (n: number, total: number) => (total ? Math.round((n / total) * 100) + '%' : 'Unrated');
const date = (iso: string) => new Date(iso).toLocaleString();

export function TagRuns({ data, busy, open, run }: Props & { open: (path: string) => void }) {
  const [size, setSize] = useState(10);
  const [chosen, choose] = useState('');
  const selected = data.runs.find((r) => r.id === chosen) ?? data.runs[0];
  return (
    <section className="org-tools">
      <div className="org-actions">
        <select
          className="select"
          aria-label="Tag sample size"
          value={size}
          onChange={(e) => setSize(+e.target.value)}
        >
          {[5, 10, 25, 50].map((n) => (
            <option key={n} value={n}>
              Up to {n} notes
            </option>
          ))}
        </select>
        <button
          className="btn btn-primary"
          disabled={busy || !data.available || !data.notes.length}
          onClick={() => {
            choose('');
            run({ op: 'sample', size }, 'Sample ready');
          }}
        >
          Run sample
        </button>
      </div>
      <p className="org-muted">
        Coverage counts sampled notes with a proposed or automatic tag. Accuracy counts correct tags among
        those you rate. Ratings leave notes and rules unchanged.
      </p>
      {data.runs.map((r) => (
        <button className="org-run" aria-pressed={r === selected} key={r.id} onClick={() => choose(r.id)}>
          <span>
            {r.model} · {date(r.saved)}
            <small>Settings {r.config}</small>
          </span>
          <span>
            {percent(r.covered, r.total)} coverage
            <small>
              {r.covered} of {r.total} notes
            </small>
          </span>
          <span>
            {r.judged ? percent(r.correct, r.judged) + ' accuracy' : 'Unrated'}
            <small>
              {r.correct} of {r.judged} rated tags correct
            </small>
          </span>
        </button>
      ))}
      {selected && (
        <>
          {selected.suggested.length > 0 && (
            <p>Recurring tags to consider for rules · {selected.suggested.map((t) => '#' + t).join(' ')}</p>
          )}
          {!selected.ratings.length && <p>No tags were proposed for this sample.</p>}
          {selected.ratings.map((r, i) => {
            const note = r.index === null ? null : data.notes[r.index];
            const q = note && note.quote !== null ? data.quotes[note.quote] : null;
            return (
              <div className="org-change" key={selected.id + i}>
                <div>
                  {note ? (
                    <button className="org-source" onClick={() => open(note.path)}>
                      {note.title}
                    </button>
                  ) : (
                    <small>Note changed or removed</small>
                  )}
                  {q && <p>{q.text}</p>}
                  <strong>#{r.tag}</strong>
                </div>
                <div className="org-actions">
                  {[true, false].map((value) => (
                    <button
                      key={String(value)}
                      className="btn"
                      disabled={busy || !note}
                      aria-pressed={r.correct === value}
                      onClick={() =>
                        run(
                          {
                            op: 'grade',
                            id: selected.id,
                            rating: i,
                            correct: r.correct === value ? null : value,
                          },
                          'Rating saved',
                        )
                      }
                    >
                      {value ? 'Correct' : 'Incorrect'}
                    </button>
                  ))}
                </div>
              </div>
            );
          })}
        </>
      )}
    </section>
  );
}

export function Layouts({ data, busy, run }: Props) {
  const [name, setName] = useState('');
  const [source, setSource] = useState('');
  const [destination, setDestination] = useState('');
  const folders = [...new Set(data.notes.map((n) => n.folder))].sort();
  const moving = data.notes.filter((n) => n.folder === source || n.folder.startsWith(source + '/'));
  const options = folders.filter((f) => f !== source && !f.startsWith(source + '/'));
  const preview = (changes: Change[]) => (
    <ul>
      {changes.map((c) => {
        const note = data.notes[c.index];
        return (
          <li key={c.index}>
            <b>{note.title}</b> · {note.folder} → {c.folder}
          </li>
        );
      })}
    </ul>
  );
  return (
    <section className="org-scroll org-tools">
      <h3>Folder layouts</h3>
      <p className="org-muted">
        Aion keeps the last ten layouts and saves one before each merge or restore. Only virtual folders
        change. Newer notes stay where they are.
      </p>
      <div className="org-actions">
        <input
          className="input"
          aria-label="Layout name"
          placeholder="Layout name"
          maxLength={60}
          value={name}
          onChange={(e) => setName(e.target.value)}
        />
        <button
          className="btn btn-primary"
          disabled={busy || !folders.length}
          onClick={() => run({ op: 'snapshot', name }, 'Layout saved')}
        >
          Save layout
        </button>
      </div>
      {folders.length > 1 && (
        <details>
          <summary>Merge folders</summary>
          <div className="org-actions">
            <select
              className="select"
              aria-label="Folder to merge"
              value={source}
              onChange={(e) => {
                setSource(e.target.value);
                setDestination('');
              }}
            >
              <option value="">From folder</option>
              {folders.map((f) => (
                <option key={f}>{f}</option>
              ))}
            </select>
            <select
              className="select"
              aria-label="Destination folder"
              value={destination}
              onChange={(e) => setDestination(e.target.value)}
            >
              <option value="">Into folder</option>
              {options.map((f) => (
                <option key={f}>{f}</option>
              ))}
            </select>
          </div>
          {source && destination && moving.length > 0 && (
            <>
              {preview(
                data.notes.flatMap((n, index) =>
                  n.folder === source || n.folder.startsWith(source + '/')
                    ? [{ index, folder: destination + n.folder.slice(source.length) }]
                    : [],
                ),
              )}
              <button
                className="btn btn-primary"
                disabled={busy || !options.includes(destination)}
                onClick={() => run({ op: 'merge', source, destination }, 'Folders merged')}
              >
                Merge {moving.length} {moving.length === 1 ? 'note' : 'notes'}
              </button>
            </>
          )}
        </details>
      )}
      {data.trees.map((tree) => (
        <details key={tree.id}>
          <summary>
            {tree.name} · {date(tree.saved)} · {tree.changes.length} changes
          </summary>
          <p className="org-muted">
            {tree.count} notes when saved · {tree.missing} unavailable
          </p>
          {preview(tree.changes)}
          <button
            className="btn"
            disabled={busy || !tree.changes.length}
            onClick={() => run({ op: 'restore', id: tree.id }, 'Layout restored')}
          >
            Restore layout
          </button>
        </details>
      ))}
    </section>
  );
}
