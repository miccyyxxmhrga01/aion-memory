import { useEffect, useId, useState } from 'react';
import type { MemoryKind, MemorySummaryItem, VaultStatus } from '../types';

interface Props {
  notes: MemorySummaryItem[];
  status: VaultStatus | null;
  onBrowse: (filter: { type?: MemoryKind; assistant?: string }) => void;
}

const types = [
  { type: 'core', name: 'Core', color: '#69ebee' },
  { type: 'episodic', name: 'Sessions', color: '#829ffe' },
  { type: 'entity', name: 'Entities', color: '#d595fc' },
] as const;
const ranges = { '12h': 12, '24h': 24, '7d': 7 };
type Range = keyof typeof ranges;

function ActivityGraph({ notes, status }: Pick<Props, 'notes' | 'status'>) {
  const id = useId();
  const [range, setRange] = useState<Range>('7d');
  const [current, setCurrent] = useState(() => new Date());
  const [cursor, setCursor] = useState<number | null>(null);
  useEffect(() => {
    const timer = window.setInterval(() => setCurrent(new Date()), 60000);
    return () => window.clearInterval(timer);
  }, []);
  const daily = range === '7d';
  const count = ranges[range];
  const format = new Intl.DateTimeFormat(undefined, daily
    ? { month: 'short', day: 'numeric' }
    : { hour: '2-digit', minute: '2-digit', hourCycle: 'h23' });
  const end = new Date(current);
  end.setMinutes(0, 0, 0);
  if (daily) end.setHours(0);
  const bins = Array.from({ length: count }, (_, i) => {
    const date = new Date(end);
    if (daily) date.setDate(end.getDate() - count + 1 + i);
    else date.setTime(end.getTime() - (count - 1 - i) * 3600000);
    return { time: date.valueOf(), label: format.format(date), edits: 0 };
  });
  for (const note of notes) {
    const at = new Date(note.mtime).valueOf();
    for (let i = count - 1; i >= 0; i--) {
      if (at >= bins[i].time) {
        bins[i].edits++;
        break;
      }
    }
  }
  const peak = Math.max(1, ...bins.map((bin) => bin.edits));
  const points = bins.map(({ edits }, i) => [i * 500 / (count - 1), 58 - 52 * edits / peak]);
  const path = points.map(([x, y], i) => {
    if (!i) return 'M0 ' + y;
    const [px, py] = points[i - 1];
    const mid = (px + x) / 2;
    return `C${mid} ${py} ${mid} ${y} ${x} ${y}`;
  }).join(' ');
  const selected = cursor === null ? null : bins[cursor];
  const describe = (bin: typeof bins[number]) => `${bin.label} · ${bin.edits} ${bin.edits === 1 ? 'note' : 'notes'}`;
  return (
    <div className="activity-chart">
      <div className="activity-heading">
        <h3 title="Notes grouped by their latest edit time">
          {selected ? describe(selected) : (status?.counts.total ?? 0) > notes.length
            ? 'Activity · latest ' + notes.length : 'Activity'}
        </h3>
        <div className="activity-ranges" role="group" aria-label="Activity period">
          {(Object.keys(ranges) as Range[]).map((key) =>
            <button key={key} type="button" aria-pressed={range === key}
              onClick={() => { setCursor(null); setRange(key); }}>{key}</button>
          )}
        </div>
      </div>
      <div className="activity-plot" role="img" aria-label={bins.map(describe).join(', ')}
        onPointerLeave={() => setCursor(null)}
        onPointerMove={(event) => {
          const rect = event.currentTarget.getBoundingClientRect();
          setCursor(Math.round((event.clientX - rect.x) * (count - 1) / rect.width));
        }}>
        <svg viewBox="0 0 500 62" preserveAspectRatio="none" aria-hidden="true">
          <defs>
            <linearGradient id={id + '-line'}>
              <stop stopColor="#6acaf5" /><stop offset=".66" stopColor="#62f8ec" /><stop offset="1" stopColor="#c599ff" />
            </linearGradient>
            <linearGradient id={id + '-fill'} x2="0" y2="1">
              <stop stopColor="#5fe7ff" stopOpacity=".37" /><stop offset="1" stopColor="#5fe7ff" stopOpacity=".015" />
            </linearGradient>
          </defs>
          <path d="M0 6H500M0 32H500M0 58H500" stroke="#b9cef933" strokeDasharray="3 5" fill="none" />
          <path d={path + ' V62H0Z'} fill={`url(#${id}-fill)`} />
          <path d={path} stroke={`url(#${id}-line)`} fill="none" strokeWidth="1.8" vectorEffect="non-scaling-stroke" />
        </svg>
        {points.map(([x, y], i) => bins[i].edits || i === cursor ? (
          <span key={i} data-cursor={i === cursor} style={{ left: x / 5 + '%', top: y / .62 + '%' }} />
        ) : null)}
      </div>
      <div className="activity-times" aria-hidden="true">
        {(daily ? [0, 1/3, 2/3, 1] : [0, .25, .5, .75, 1]).map((position) =>
          <span key={position}>{bins[Math.round(position * (count - 1))].label}</span>)}
      </div>
    </div>
  );
}

export function VaultActivity({ notes, status, onBrowse }: Props) {
  const counts = status?.counts;
  const total = counts?.total || 0;
  const byAuthor = new Map<string, number>();
  for (const { assistant } of notes) {
    if (assistant) byAuthor.set(assistant, (byAuthor.get(assistant) || 0) + 1);
  }
  const authors = [...byAuthor].sort((a, b) => b[1] - a[1]).slice(0, 3);
  return (
    <>
      <div className="activity-total">
        <button type="button" aria-label={`Browse all ${total} memories`} onClick={() => onBrowse({})}
          className="activity-count">
          <b>{total.toLocaleString()}</b> {total === 1 ? 'memory' : 'memories'}
        </button>
        <div className="activity-split" aria-hidden="true">
          {types.map(({ type, color }) => counts?.[type]
            ? <i key={type} style={{ flex: counts[type], background: color }} /> : null)}
        </div>
        <div className="activity-legend">
          {types.map(({ name, type, color }) => (
            <button type="button" key={type} onClick={() => onBrowse({ type })}>
              <i style={{ background: color }} />{name}<b>{counts?.[type].toLocaleString() ?? 0}</b>
            </button>
          ))}
        </div>
      </div>
      <ActivityGraph notes={notes} status={status} />
      <div className="activity-authors">
        <div className="activity-heading">
          <h3>Assistants</h3>
          {total > notes.length && <small>Latest {notes.length}</small>}
        </div>
        {!authors.length && <span>No attributed notes</span>}
        {authors.map(([name, amount], i) => (
          <button type="button" key={name} onClick={() => onBrowse({ assistant: name })}>
            <strong title={name}>{name}</strong>
            <span><i style={{ width: amount * 100 / notes.length + '%', background: types[i].color }} /></span>
            <b>{amount}</b>
          </button>
        ))}
      </div>
    </>
  );
}
