import { useEffect, useMemo, useRef, useState } from 'react';
import { ArrowUpRight, Brain, ChevronRight, Search, X } from 'lucide-react';
import { Charts, AxisPicker } from './Charts';
import {
  interpret,
  panels,
  post,
  values,
  type Axis,
  type Citation,
  type Insights,
  type Original,
  type Panel,
  type RecordItem,
  type Scope,
} from './exploration';
import type { AppView } from '../types';

type Props = {
  onOpen: (path: string, line?: number, turn?: string) => void;
  onMap: (paths: string[]) => void;
  navigate: (view: AppView) => void;
  askRequest: number;
  active: boolean;
};
type Hit = Original & { snippet: string; turn: string; role: string };
type Answer = { mode: string; sources: Citation[] };
type Results = { text: string; answer: Answer; archive: Hit[] };
const defaults: Scope = { axis: 'project', value: '', since: '', until: '', moment: 'created' };
const examples = ['Show my timeline this month', 'Compare topic waves', 'Chart projects by month'];
const msg = (e: unknown) => (e instanceof Error ? e.message : 'Could not open this view.');
const paths = (result: Results) => [
  ...result.answer.sources.map((v) => v.path),
  ...result.archive.map((v) => 'source:' + v.id),
];
const title = (item: RecordItem) => [item.project, item.assistant, item.kind].filter(Boolean).join(' · ');

export function ExploreView({ onOpen, onMap, navigate, active, askRequest }: Props) {
  const [items, setItems] = useState<RecordItem[]>([]);
  const [insights, setInsights] = useState<Insights>();
  const [panel, setPanel] = useState<Panel>('ask');
  const [scope, setScope] = useState(defaults);
  const [row, setRow] = useState<Axis>('project');
  const [column, setColumn] = useState<Axis>('month');
  const [form, setForm] = useState('Table');
  const [query, setQuery] = useState('');
  const [archive, setArchive] = useState(false);
  const [results, setResults] = useState<Results>();
  const [failure, setFailure] = useState('');
  const [busy, setBusy] = useState(false);
  const [revision, setRevision] = useState(0);
  const [subset, setSubset] = useState<{ group: RecordItem[]; heading: string }>();
  const queued = useRef('');
  const ticket = useRef(0);
  const box = useRef<HTMLInputElement>(null);
  const topics = useMemo(() => {
    const dict = new Map<string, string[]>();
    for (const topic of insights?.topics ?? [])
      for (const path of topic.paths) {
        const names = dict.get(path) ?? [];
        names.push(topic.topic);
        dict.set(path, names);
      }
    return dict;
  }, [insights]);
  const group = (s: Scope) =>
    items.filter(
      (i) =>
        (!s.since || i[s.moment] >= s.since) &&
        (!s.until || i[s.moment] <= s.until) &&
        (!s.value || values(i, s.axis, s.moment, topics).includes(s.value)),
    );
  const visible = group(scope).sort((a, b) => b[scope.moment].localeCompare(a[scope.moment]));
  const visiblePaths = new Set(visible.map((i) => i.path));
  const options = Array.from(
    new Set(items.flatMap((item) => values(item, scope.axis, scope.moment, topics))),
  ).sort();
  const filter = (v: Partial<Scope>) => {
    ticket.current++;
    setBusy(false);
    setScope({ ...scope, ...v });
    setSubset(undefined);
    setResults(undefined);
    setFailure('');
  };
  const drill = (group: RecordItem[], heading: string) => setSubset({ group, heading });
  const change = (v: Panel) => {
    setPanel(v);
    setSubset(undefined);
    setFailure('');
    if (v === 'waves') setRow('topic');
    if (v === 'table') setRow('project');
  };
  useEffect(() => {
    if (!active) return;
    const ctrl = new AbortController();
    let pending = false;
    const load = async () => {
      if (pending || document.hidden) return;
      pending = true;
      try {
        const [index, summary] = await Promise.all([
          post<RecordItem[]>('explore/index', {}, ctrl.signal),
          post<Insights>('knowledge/insights', {}, ctrl.signal),
        ]);
        if (!ctrl.signal.aborted) {
          setItems(index);
          setInsights(summary);
        }
      } catch (e) {
        if (!ctrl.signal.aborted) setFailure(msg(e));
      } finally {
        pending = false;
      }
    };
    void load();
    const timer = window.setInterval(load, 30000);
    return () => {
      ctrl.abort();
      clearInterval(timer);
      ticket.current++;
      queued.current = '';
      setBusy(false);
    };
  }, [active, revision]);

  const execute = async (text: string, literal = false) => {
    if (!insights) {
      queued.current = text;
      return;
    }
    const id = ++ticket.current;
    const action = literal ? { panel: 'ask' as const, query: text } : interpret(text, items);
    setBusy(false);
    setFailure('');
    setSubset(undefined);
    if (action.view) {
      navigate(action.view);
      return;
    }
    const next = { ...scope, ...action.scope };
    if (next.since && next.until && next.since > next.until) {
      setFailure('Choose an end date on or after the start date.');
      return;
    }
    setScope(next);
    if (action.panel) change(action.panel);
    if (action.rows) setRow(action.rows);
    if (action.columns) setColumn(action.columns);
    if (action.chart) setForm(action.chart);
    setResults(undefined);
    const term = action.query?.trim();
    const scoped = group(next);
    if (!term) {
      if (action.map && scoped.length) onMap(scoped.map((i) => i.path));
      return;
    }
    setBusy(true);
    try {
      const [answer, hits] = await Promise.all([
        post<Answer>('explore/ask', {
          query: term,
          limit: 12,
          ...(scoped.length === items.length ? {} : { paths: scoped.map((i) => i.path) }),
        }),
        archive ? post<Hit[]>('explore/archive', { query: term }) : Promise.resolve([]),
      ]);
      if (id !== ticket.current) return;
      const data = { text: term, answer, archive: hits };
      setResults(data);
      if (action.map && paths(data).length) onMap(paths(data));
    } catch (e) {
      if (id === ticket.current) setFailure(msg(e));
    } finally {
      if (id === ticket.current) setBusy(false);
    }
  };
  useEffect(() => {
    if (askRequest) {
      change('ask');
      box.current?.focus();
      box.current?.select();
    }
  }, [askRequest]);
  useEffect(() => {
    if (!active || !insights || !queued.current) return;
    const text = queued.current;
    queued.current = '';
    void execute(text);
  }, [insights, active]);
  const rows = (entries: RecordItem[]) =>
    entries.map((i, index) => (
      <div key={i.path} className="lens-event">
        <time>{entries[index - 1]?.[scope.moment] !== i[scope.moment] ? i[scope.moment] : ''}</time>
        <button onClick={() => onOpen(i.path)}>
          <span>
            <b>{i.title}</b>
            <small>{title(i)}</small>
          </span>
          <ChevronRight size={16} />
        </button>
      </div>
    ));
  const citations = (list: Citation[]) =>
    list.map((v, i) => (
      <button
        className="lens-cite"
        key={v.path + '-' + v.line + '-' + i}
        onClick={() => onOpen(v.path, v.line)}
      >
        <span>{i + 1}</span>
        <span>
          <b>{v.title}</b>{' '}
          <small>
            Line {v.line} · {v.modified}
          </small>
          <span>{v.excerpt}</span>
        </span>
        <ArrowUpRight size={16} />
      </button>
    ));
  const map = (p: string[]) => (
    <button type="button" className="btn btn-primary" disabled={!p.length} onClick={() => onMap(p)}>
      <Brain size={16} />
      Show {p.length} on brain
    </button>
  );
  const prompt = (s: string) => (
    <button
      type="button"
      key={s}
      onClick={() => {
        setQuery(s);
        void execute(s);
      }}
    >
      {s}
    </button>
  );
  return (
    <section className="lens" aria-label="Ask Aion" hidden={!active}>
      <div className="lens-question">
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void execute(query);
          }}
        >
          <Search size={19} />
          <input
            ref={box}
            aria-label="Ask Aion or give a command"
            maxLength={500}
            required
            placeholder="Ask about a decision, open a timeline or chart projects by month"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          <button className="btn btn-primary" disabled={busy}>
            Ask Aion
          </button>
        </form>
      </div>
      <div className="lens-scroll-y">
        <div className="lens-tabs">
          {(Object.keys(panels) as Panel[]).map((p) => (
            <button key={p} aria-pressed={panel === p} onClick={() => change(p)}>
              {panels[p]}
            </button>
          ))}
        </div>
        <div className="lens-controls">
          <label>
            Date
            <select
              value={scope.moment}
              onChange={(e) => filter({ moment: e.target.value as Scope['moment'] })}
            >
              <option value="created">Created</option>
              <option value="modified">Last edit</option>
            </select>
          </label>
          <label>
            From
            <input
              type="date"
              value={scope.since}
              max={scope.until}
              onChange={(e) => filter({ since: e.target.value })}
            />
          </label>
          <label>
            Through
            <input
              type="date"
              value={scope.until}
              min={scope.since}
              onChange={(e) => filter({ until: e.target.value })}
            />
          </label>
          <AxisPicker label="Filter" axis={scope.axis} change={(axis) => filter({ axis, value: '' })} />
          <label>
            Value
            <select value={scope.value} onChange={(e) => filter({ value: e.target.value })}>
              <option value="">All</option>
              {options.map((v) => (
                <option key={v}>{v}</option>
              ))}
            </select>
          </label>
          <button className="btn" onClick={() => filter(defaults)}>
            Reset
          </button>
          <small>
            {visible.length} of {items.length} notes
          </small>
        </div>
        {panel === 'ask' && (
          <label className="lens-check">
            <input
              type="checkbox"
              checked={archive}
              onChange={(e) => {
                setArchive(e.target.checked);
                filter({});
              }}
            />
            Also search all archived sources by keyword
          </label>
        )}
        {failure && (
          <p role="alert">
            {failure}{' '}
            <button
              className="btn"
              onClick={() => {
                setRevision((v) => v + 1);
                setFailure('');
              }}
            >
              Refresh
            </button>
          </p>
        )}
        {(!insights || busy) && !failure && (
          <p role="status">{busy ? 'Searching passages…' : 'Reading the vault…'}</p>
        )}
        {insights &&
          !busy &&
          !failure &&
          (subset ? (
            <>
              <div className="lens-subhead">
                <button className="btn" onClick={() => setSubset(undefined)}>
                  Back to {panels[panel].toLowerCase()}
                </button>
                <h2>{subset.heading}</h2>
                {map(subset.group.map((i) => i.path))}
              </div>
              {rows(subset.group)}
            </>
          ) : (
            <>
              {panel === 'ask' &&
                (results ? (
                  <>
                    <div className="lens-subhead">
                      <h2>{results.text}</h2>
                      <small>{results.answer.mode === 'hybrid' ? 'Meaning and keywords' : 'Keywords'}</small>
                      {map(paths(results))}
                      <button
                        className="bar-icon"
                        aria-label="Clear results"
                        onClick={() => {
                          setQuery('');
                          setResults(undefined);
                        }}
                      >
                        <X size={16} />
                      </button>
                    </div>
                    {!paths(results).length && (
                      <p>No matching evidence. Try a different phrase or clear your filters.</p>
                    )}
                    {citations(results.answer.sources)}
                    {results.archive.map((v, i) => (
                      <button
                        className="lens-cite"
                        key={v.id}
                        onClick={() => onOpen('source:' + v.id, undefined, v.turn)}
                      >
                        <span>{results.answer.sources.length + i + 1}</span>
                        <span>
                          <b>{v.title}</b>{' '}
                          <small>
                            {v.source} · {v.role}
                          </small>
                          <span>{v.snippet}</span>
                        </span>
                        <ArrowUpRight size={16} />
                      </button>
                    ))}
                  </>
                ) : (
                  <div className="lens-start">
                    <h2>Find a note or explore your work</h2>
                    <p>
                      Answers show the original passages. Open one to check its source, or light up the
                      matching memories on the brain.
                    </p>
                    <div className="lens-examples">{examples.map(prompt)}</div>
                    {query && (
                      <button className="btn" onClick={() => void execute(query, true)}>
                        Search as text
                      </button>
                    )}
                    {!!insights.topics.length && (
                      <>
                        <h3>Recurring topics</h3>
                        <div className="lens-examples">
                          {insights.topics.slice(0, 10).map((t) => prompt(t.topic))}
                        </div>
                      </>
                    )}
                  </div>
                ))}
              {panel === 'timeline' && (
                <>
                  <div className="lens-subhead">
                    <h2>{scope.moment === 'created' ? 'Creation timeline' : 'Last edit timeline'}</h2>
                    {map(visible.map((i) => i.path))}
                  </div>
                  {visible.length ? rows(visible) : <p>No notes in this period.</p>}
                </>
              )}
              {(panel === 'waves' || panel === 'table') && (
                <Charts
                  items={visible}
                  topics={topics}
                  moment={scope.moment}
                  row={row}
                  setRow={setRow}
                  column={column}
                  setColumn={setColumn}
                  form={form}
                  setForm={setForm}
                  waves={panel === 'waves'}
                  drill={drill}
                />
              )}
              {panel === 'projects' && (
                <>
                  {!insights.projects.some((p) => p.paths.some((path) => visiblePaths.has(path))) && (
                    <p>No projects in this selection.</p>
                  )}
                  {insights.projects.map((p) => {
                    const matches = visible.filter(
                      (i) => i.project?.toLowerCase() === p.project.toLowerCase(),
                    );
                    if (!matches.length) return null;
                    const evidence = p.summary.filter((v) => visiblePaths.has(v.path));
                    return (
                      <article key={p.project}>
                        <div className="lens-subhead">
                          <h2>{p.project}</h2>
                          <button className="btn" onClick={() => drill(matches, p.project)}>
                            Browse {matches.length} notes
                          </button>
                          {map(matches.map((i) => i.path))}
                        </div>
                        {evidence.length ? citations(evidence) : rows(matches.slice(0, 3))}
                      </article>
                    );
                  })}
                </>
              )}
            </>
          ))}
      </div>
    </section>
  );
}
