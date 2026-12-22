import { useState } from 'react';
import { dimensions, series, type Axis, type Moment, type RecordItem } from './exploration';

type Props = {
  items: RecordItem[];
  topics: Map<string, string[]>;
  moment: Moment;
  row: Axis;
  setRow: (v: Axis) => void;
  column: Axis;
  setColumn: (v: Axis) => void;
  form: string;
  setForm: (v: string) => void;
  waves: boolean;
  drill: (items: RecordItem[], heading: string) => void;
};
const ink = ['var(--cyan)', '#ae9aff', '#f2b36e', '#ee91bd', '#8cdfb3', '#88b5fd'];

export function AxisPicker({
  label,
  axis,
  change,
}: {
  label: string;
  axis: Axis;
  change: (axis: Axis) => void;
}) {
  return (
    <label>
      {label}
      <select value={axis} onChange={(e) => change(e.target.value as Axis)}>
        {Object.entries(dimensions).map(([key, name]) => (
          <option key={key} value={key}>
            {name}
          </option>
        ))}
      </select>
    </label>
  );
}

function buckets(keys: string[], scale: Axis) {
  if (keys.length < 2 || !['day', 'month', 'year'].includes(scale)) return keys;
  const width = { day: 10, month: 7, year: 4 }[scale as 'day' | 'month' | 'year'];
  const cursor = new Date(keys[0] + '-01-01'.slice(0, 10 - width) + 'T00:00:00Z');
  const result: string[] = [];
  // Fill quiet intervals without allocating a day for every date in a centuries-long archive.
  while (Number.isFinite(cursor.getTime()) && result.length < 750) {
    const current = cursor.toISOString().slice(0, width);
    result.push(current);
    if (current === keys[keys.length - 1]) return result;
    if (scale === 'day') cursor.setUTCDate(cursor.getUTCDate() + 1);
    if (scale === 'month') cursor.setUTCMonth(cursor.getUTCMonth() + 1);
    if (scale === 'year') cursor.setUTCFullYear(cursor.getUTCFullYear() + 1);
  }
  return keys;
}

export function Charts({
  items,
  topics,
  moment,
  row,
  setRow,
  column,
  setColumn,
  form,
  setForm,
  waves,
  drill,
}: Props) {
  const [scale, setScale] = useState<Axis>('month');
  const [smooth, setSmooth] = useState(false);
  const [selected, setSelected] = useState<string[]>([]);
  const x = waves ? scale : column;
  const { rows, columns, cells } = series(items, row, x, moment, topics);
  const totals = new Map<string, number>();
  const columnTotals = new Map<string, number>();
  let peak = 1;
  for (const [name, group] of cells) {
    let total = 0;
    for (const [key, entries] of group) {
      total += entries.length;
      columnTotals.set(key, (columnTotals.get(key) ?? 0) + entries.length);
      peak = Math.max(peak, entries.length);
    }
    totals.set(name, total);
  }
  const names = rows.sort((a, b) => totals.get(b)! - totals.get(a)!);
  const picked = selected.filter((r) => cells.has(r));
  const shown = picked.length ? picked : names.slice(0, Math.min(4, names.length));
  const ticks = waves ? buckets(columns, scale) : columns;
  const lineHeight = 156;
  const width = Math.max(580, ticks.length * 64);
  const position = (i: number) =>
    ticks.length === 1 ? width / 2 : 34 + (i * (width - 68)) / (ticks.length - 1);
  return (
    <>
      <div className="lens-controls">
        <AxisPicker
          label={waves ? 'Compare' : 'Rows'}
          axis={row}
          change={(v) => {
            setRow(v);
            setSelected([]);
          }}
        />
        {waves ? (
          <>
            <label>
              Period
              <select value={scale} onChange={(e) => setScale(e.target.value as Axis)}>
                <option value="day">Day</option>
                <option value="month">Month</option>
                <option value="year">Year</option>
              </select>
            </label>
            <label className="lens-check">
              <input type="checkbox" checked={smooth} onChange={(e) => setSmooth(e.target.checked)} />
              Three-period average
            </label>
          </>
        ) : (
          <>
            <AxisPicker label="Columns" axis={column} change={setColumn} />
            <label>
              Display
              <select value={form} onChange={(e) => setForm(e.target.value)}>
                {['Table', 'Heatmap', 'Bars', 'Dots', 'Row %', 'Column %'].map((v) => (
                  <option key={v}>{v}</option>
                ))}
              </select>
            </label>
          </>
        )}
      </div>
      {!items.length ? (
        <p>No entries match these filters.</p>
      ) : waves ? (
        <>
          <div className="lens-wave-key" aria-label="Series">
            {names.map((name) => (
              <button
                key={name}
                aria-pressed={shown.includes(name)}
                style={{ color: ink[shown.indexOf(name)] }}
                onClick={() => {
                  setSelected(
                    shown.includes(name) ? shown.filter((n) => n !== name) : [...shown.slice(-5), name],
                  );
                }}
              >
                {name}
              </button>
            ))}
          </div>
          <div className="lens-scroll">
            <svg
              className="lens-waves"
              width={width}
              viewBox={`0 0 ${width} 230`}
              aria-label="Notes per period"
            >
              {[0, 0.5, 1].map((f) => (
                <g key={f}>
                  <line
                    x1={32}
                    x2={width - 20}
                    y1={20 + lineHeight * f}
                    y2={20 + lineHeight * f}
                    stroke="currentColor"
                    opacity=".17"
                  />
                  <text x={4} y={24 + lineHeight * f}>
                    {peak * (1 - f)}
                  </text>
                </g>
              ))}
              {ticks.map((t, i) => (
                <text key={t} x={position(i)} y={205} textAnchor="middle">
                  {t}
                </text>
              ))}
              {shown.map((r, j) => {
                const values = ticks.map((t) => cells.get(r)?.get(t)?.length ?? 0);
                const yy = values.map((v, i) => {
                  const chunk = values.slice(Math.max(i - 2, 0), i + 1);
                  return (
                    20 +
                    lineHeight * (1 - (smooth ? chunk.reduce((a, b) => a + b, 0) / chunk.length : v) / peak)
                  );
                });
                return (
                  <g key={r}>
                    <polyline
                      points={yy.map((y, i) => position(i) + ',' + y).join(' ')}
                      stroke={ink[j]}
                      strokeWidth="2.5"
                      fill="none"
                      strokeLinejoin="round"
                    />
                    {ticks.map((t, i) => (
                      <circle
                        key={t}
                        cx={position(i)}
                        cy={yy[i]}
                        r="4"
                        fill={ink[j]}
                        tabIndex={values[i] ? 0 : undefined}
                        role={values[i] ? 'button' : undefined}
                        onClick={() => {
                          if (values[i]) drill(cells.get(r)!.get(t)!, r + ' · ' + t);
                        }}
                        onKeyDown={(e) => {
                          if (values[i] && ['Enter', ' '].includes(e.key))
                            drill(cells.get(r)!.get(t)!, r + ' · ' + t);
                        }}
                      >
                        <title>
                          {r} · {t} · {values[i]} notes
                        </title>
                      </circle>
                    ))}
                  </g>
                );
              })}
            </svg>
          </div>
          <p className="lens-hint">Select up to six series. Open a point to see the notes for that period.</p>
        </>
      ) : (
        <>
          <div className="lens-scroll">
            <table className="lens-table">
              <thead>
                <tr>
                  <th>{dimensions[row]}</th>
                  {columns.map((c) => (
                    <th key={c}>{c}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {names.map((r) => (
                  <tr key={r}>
                    <th scope="row">{r}</th>
                    {columns.map((c) => {
                      const group = cells.get(r)?.get(c) ?? [];
                      const n = group.length;
                      const divisor =
                        form === 'Row %' ? totals.get(r)! : form === 'Column %' ? columnTotals.get(c)! : 0;
                      return (
                        <td key={c}>
                          <button
                            disabled={!n}
                            title={r + ' · ' + c + ' · ' + n}
                            style={{
                              background:
                                form === 'Heatmap'
                                  ? `rgba(67,205,218,${(n / peak) * 0.5})`
                                  : form === 'Bars'
                                    ? `linear-gradient(to right,#47cdda42 ${(n / peak) * 100}%,transparent 0)`
                                    : undefined,
                            }}
                            onClick={() => drill(group, r + ' · ' + c)}
                          >
                            {form === 'Dots' && n > 0 && (
                              <i style={{ width: 5 + Math.sqrt(n / peak) * 14 }} />
                            )}
                            {n ? (divisor ? ((n / divisor) * 100).toFixed(1) + '%' : n) : '—'}
                          </button>
                        </td>
                      );
                    })}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <p className="lens-hint">
            Open a count to inspect its notes. Notes with several tags or topics count in each group.
          </p>
        </>
      )}
    </>
  );
}
