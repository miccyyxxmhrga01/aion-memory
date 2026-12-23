import { useState } from 'react';
import { Check, Plus, SlidersHorizontal, Trash2, Undo2, X } from 'lucide-react';
import type { Organizer, OrganizerSettings } from './OrganizeView';

import { TagRuns, type RunTool } from './OrganizerTools';

interface ReviewProps {
  run: RunTool;
  data: Organizer;
  busy: boolean;
  open: (path: string, line?: number) => void;
  decide: (id: string, outcome: 'accept' | 'reject' | 'current' | 'undo') => void;
}

function changes({ tags, folder }: { tags: string[]; folder: string }) {
  return [folder, ...tags.map((t) => '#' + t)].filter(Boolean).join('  ');
}

export function OrganizeReview({ data, busy, open, decide, run }: ReviewProps) {
  const stale = data.notes.filter((n) => n.stale).reverse();
  const [tab, select] = useState(
    data.suggestions.length ? 'Suggestions' : stale.length ? 'Stale' : 'Suggestions',
  );
  const counts = { Suggestions: data.suggestions.length, Stale: stale.length, History: data.history.length, 'Tag runs': data.runs.length };
  const source = (note: Organizer['notes'][number]) => {
    const q = note.quote === null ? undefined : data.quotes[note.quote];
    return (
      <>
        <button className="org-source" title={note.path} onClick={() => open(note.path, q?.line)}>
          {note.title}
          {q && ' · L' + q.line}
        </button>
        {q && (
          <p>
            {q.text}
            {q.truncated ? '…' : ''}
          </p>
        )}
      </>
    );
  };
  return (
    <div className="org-review">
      <nav aria-label="Review filters" className="org-filters">
        {Object.entries(counts).map(([name, n]) => (
          <button key={name} aria-pressed={name === tab} onClick={() => select(name)}>
            {name} ({n})
          </button>
        ))}
      </nav>
      <div className="org-scroll" key={tab} tabIndex={0}>
        {tab === 'Tag runs' && <TagRuns data={data} busy={busy} open={open} run={run} />}
        {tab === 'Suggestions' && (
          <>
            <p className="org-muted">
              Review suggested tags and virtual folders. Undo a decision in History.
            </p>
            {!data.suggestions.length && (
              <p className="org-empty">
                No pending suggestions. Create a rule or tag similar notes to guide the model.
              </p>
            )}
            {data.suggestions.map((item) => {
              const note = data.notes[item.index];
              const neighbor = item.source === null ? null : data.notes[item.source];
              return (
                <div className="org-change" key={item.id}>
                  <div>
                    {source(note)}
                    <strong>
                      {item.folder && note.folder + ' → '}
                      {changes(item)}
                    </strong>
                    <div className="org-muted">
                      {neighbor ? (
                        <button className="org-source" onClick={() => open(neighbor.path)}>
                          {item.reason}
                        </button>
                      ) : (
                        item.reason
                      )}
                    </div>
                  </div>
                  <div className="org-actions">
                    <button className="btn" disabled={busy} onClick={() => decide(item.id, 'reject')}>
                      <X size={14} />
                      Reject
                    </button>
                    <button
                      className="btn btn-primary"
                      disabled={busy}
                      onClick={() => decide(item.id, 'accept')}
                    >
                      <Check size={14} />
                      Accept
                    </button>
                  </div>
                </div>
              );
            })}
          </>
        )}
        {tab === 'Stale' && (
          <>
            <p className="org-muted">
              These notes have gone {data.settings.days} days without an edit or review. Marking one current
              restarts the timer.
            </p>
            {!stale.length && <div className="org-empty">No notes are due for review.</div>}
            {stale.map((note) => (
              <div className="org-change" key={note.path}>
                <div>
                  {source(note)}
                  <span className="org-warn">
                    Last edited {note.modified} ({note.age} days ago)
                  </span>
                </div>
                <button className="btn" disabled={busy} onClick={() => decide(note.stale!, 'current')}>
                  <Check size={14} />
                  Mark current
                </button>
              </div>
            ))}
          </>
        )}
        {tab === 'History' && (
          <>
            <p className="org-muted">
              Decisions apply to the exact version you reviewed. Editing the source clears its decisions.
            </p>
            {!data.history.length && <p className="org-empty">No decisions yet for these notes.</p>}
            {data.history.map((item) => (
              <div className="org-change" key={item.id}>
                <div>
                  {source(data.notes[item.index])}
                  <span className="org-muted">
                    {item.day} ·{' '}
                    {{ accept: 'Accepted', reject: 'Rejected', current: 'Marked current' }[item.outcome]}{' '}
                  </span>
                  <strong>{changes(item)}</strong>
                </div>
                <button className="btn" disabled={busy} onClick={() => decide(item.id, 'undo')}>
                  <Undo2 size={14} />
                  Undo
                </button>
              </div>
            ))}
          </>
        )}
      </div>
    </div>
  );
}

type Rule = OrganizerSettings['rules'][number];
const models = {
  tfidf:
    'TF-IDF compares words across this vault. It suggests tags from similar notes or recurring title words.',
  potion:
    'Potion compares meaning using the optional local model installed for Aion search. It can match different words about the same subject.',
  rules: 'Only exact text, tag and project rules run. Similarity rules pause until you choose a model.',
};

export function OrganizeRules({
  settings,
  busy,
  save,
}: {
  settings: OrganizerSettings;
  busy: boolean;
  save: (settings: OrganizerSettings) => void;
}) {
  const [draft, set] = useState(settings);
  const updateRule = (index: number, patch: Partial<Rule>) =>
    set({ ...draft, rules: draft.rules.map((rule, i) => (i === index ? { ...rule, ...patch } : rule)) });
  const append = () =>
    set({
      ...draft,
      rules: [
        ...draft.rules,
        {
          field: 'contains',
          match: '',
          folder: '',
          tags: [],
          automatic: false,
        },
      ],
    });
  const dirty = JSON.stringify(draft) !== JSON.stringify(settings);
  return (
    <form
      className="org-settings"
      onSubmit={(event) => {
        event.preventDefault();
        save({
          ...draft,
          rules: draft.rules.map((rule) => ({ ...rule, tags: rule.tags.filter((t) => t.trim()) })),
        });
      }}
    >
      <div className="org-scroll">
        <div className="org-controls">
          <label>
            Organizing model
            <select
              className="select"
              value={draft.model}
              onChange={(e) => set({ ...draft, model: e.target.value as OrganizerSettings['model'] })}
            >
              <option value="tfidf">TF-IDF · local</option>
              <option value="potion">Potion 8M · local</option>
              <option value="rules">Exact rules only</option>
            </select>
          </label>
          <label>
            Stale after (days)
            <input
              className="input"
              required
              type="number"
              min={1}
              max={3650}
              value={draft.days || ''}
              onChange={(e) => set({ ...draft, days: Number(e.target.value) })}
            />
          </label>
        </div>
        <p className="org-muted">{models[draft.model]} Notes stay on this device.</p>
        <h2>Tag and folder rules</h2>
        <p className="org-muted">
          Rules check the original note. Tags combine and the first automatic folder wins. Accepted
          suggestions take priority. Removing a rule clears its automatic labels.
        </p>
        {draft.rules.map((rule, i) => (
          <fieldset className="org-rule" key={i}>
            <legend>Rule {i + 1}</legend>
            <label>
              Match by
              <select
                className="select"
                value={rule.field}
                onChange={(e) => updateRule(i, { field: e.target.value as Rule['field'] })}
              >
                <option value="contains">Text contains</option>
                <option value="project">Project equals</option>
                <option value="tag">Note has tag</option>
                <option value="similar">AI similarity</option>
              </select>
            </label>
            <label>
              {rule.field === 'similar' ? 'Example of the topic' : 'Match'}
              <input
                className="input"
                required
                maxLength={180}
                value={rule.match}
                placeholder={rule.field === 'similar' ? 'Restoring backup copies' : 'backup'}
                onChange={(e) => updateRule(i, { match: e.target.value })}
              />
            </label>
            <label>
              Add tags
              <input
                className="input"
                required={!rule.folder.trim()}
                value={rule.tags.join(',')}
                placeholder="ops, storage"
                onChange={(e) => updateRule(i, { tags: e.target.value.split(',') })}
              />
            </label>
            <label>
              Virtual folder
              <input
                className="input"
                maxLength={100}
                value={rule.folder}
                placeholder="Work/Recovery"
                onChange={(e) => updateRule(i, { folder: e.target.value })}
              />
            </label>
            <div className="org-rule-actions">
              <label>
                <input
                  type="checkbox"
                  checked={rule.automatic}
                  onChange={(e) => updateRule(i, { automatic: e.target.checked })}
                />
                Apply automatically
              </label>
              {rule.field === 'similar' && draft.model === 'rules' && (
                <small className="org-warn">Paused</small>
              )}
              <button
                className="btn btn-ghost"
                type="button"
                aria-label={'Remove rule ' + (i + 1)}
                onClick={() => set({ ...draft, rules: draft.rules.filter((_, n) => i !== n) })}
              >
                <Trash2 size={14} />
                Remove
              </button>
            </div>
          </fieldset>
        ))}
        <button className="btn" type="button" onClick={append} disabled={draft.rules.length >= 24}>
          <Plus size={15} />
          Add rule
        </button>
      </div>
      <footer className="org-actions">
        <button className="btn" type="button" disabled={!dirty || busy} onClick={() => set(settings)}>
          Reset edits
        </button>
        <button className="btn btn-primary" disabled={!dirty || busy} type="submit">
          <SlidersHorizontal size={15} />
          Save changes
        </button>
      </footer>
    </form>
  );
}
