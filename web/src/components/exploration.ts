import { request } from '../api/client';
import type { AppView } from '../types';

export function post<T>(url: string, body: object = {}, signal?: AbortSignal) {
  return request<T>('/api/' + url, {
    method: 'POST',
    headers: { 'X-Aion-Local': '1' },
    body: JSON.stringify(body),
    signal,
  });
}

export type Citation = {
  title: string;
  path: string;
  excerpt: string;
  line: number;
  project?: string;
  modified?: string;
  date?: string | null;
  basis?: string;
  source?: string;
  turn?: string;
  role?: string;
  author?: string;
  assistant?: string;
};
export type Original = { id: string; title: string; source: string; created: string };
export type RecordItem = {
  path: string;
  title: string;
  project: string | null;
  assistant: string | null;
  created: string;
  modified: string;
  kind: string;
  folder: string;
  tags: string[];
};
export type Insights = {
  total: number;
  projects: { project: string; count: number; paths: string[]; summary: Citation[] }[];
  topics: { topic: string; paths: string[] }[];
};
export type Moment = 'created' | 'modified';
export const dimensions = {
  project: 'Project',
  month: 'Month',
  tag: 'Tag',
  assistant: 'Assistant',
  folder: 'Folder',
  kind: 'Kind',
  day: 'Day',
  year: 'Year',
  topic: 'Topic',
};
export type Axis = keyof typeof dimensions;
export const panels = {
  ask: 'Answers',
  timeline: 'Timeline',
  waves: 'Topic waves',
  table: 'Tables & charts',
  projects: 'Insights',
};
export type Panel = keyof typeof panels;
export type Period = { since: string; until: string };
export type Scope = Period & { axis: Axis; value: string; moment: Moment };
export type Command = {
  panel?: Panel;
  rows?: Axis;
  columns?: Axis;
  scope?: Partial<Scope>;
  view?: AppView;
  query?: string;
  map?: boolean;
  chart?: 'Bars' | 'Table' | 'Heatmap';
};

export function values(item: RecordItem, axis: Axis, moment: Moment, topics: Map<string, string[]>) {
  const date = item[moment];
  if (axis === 'day') return [date];
  if (axis === 'month') return [date.slice(0, 7)];
  if (axis === 'year') return [date.slice(0, 4)];
  if (axis === 'topic') return topics.get(item.path) ?? ['No recurring topic'];
  if (axis === 'tag') return item.tags.length ? item.tags : ['Untagged'];
  return [item[axis] || 'Unassigned'];
}

function iso(d: Date) {
  return [
    d.getFullYear(),
    String(d.getMonth() + 1).padStart(2, '0'),
    String(d.getDate()).padStart(2, '0'),
  ].join('-');
}

function period(text: string, now: Date): Period | undefined {
  const y = now.getFullYear(),
    m = now.getMonth(),
    d = now.getDate();
  const dates = text.match(/\b\d{4}-\d\d-\d\d\b/g);
  if (dates) return { since: dates[0], until: dates[1] ?? dates[0] };
  if (/\b(all time|all dates)\b/.test(text)) return { since: '', until: '' };
  if (/\b(today|yesterday)\b/.test(text)) {
    const day = iso(new Date(y, m, d - Number(text.includes('yesterday'))));
    return { since: day, until: day };
  }
  if (/\b(last|this) week\b/.test(text)) {
    const monday = d - ((now.getDay() + 6) % 7) - (text.includes('last week') ? 7 : 0);
    return { since: iso(new Date(y, m, monday)), until: iso(new Date(y, m, monday + 6)) };
  }
  const span = text.match(/\blast (\d{1,3}) days?\b/);
  if (span) return { since: iso(new Date(y, m, d - Math.max(0, Number(span[1]) - 1))), until: iso(now) };
  const named = 'january february march april may june july august september october november december'
    .split(' ')
    .findIndex((name) => new RegExp('\\b' + name + '\\b').test(text));
  const year = Number(text.match(/\b(?:19|20)\d\d\b/)?.[0] ?? y);
  if (named >= 0 || /\b(last|this) month\b/.test(text)) {
    const month = named >= 0 ? named : m - Number(text.includes('last month'));
    return { since: iso(new Date(year, month, 1)), until: iso(new Date(year, month + 1, 0)) };
  }
  if (/\b(?:19|20)\d\d\b/.test(text)) return { since: year + '-01-01', until: year + '-12-31' };
}

// Only an allowlisted set of read-only actions. Unrecognized input is a question.
export function interpret(input: string, items: RecordItem[], now = new Date()): Command {
  const text = input.trim().toLowerCase();
  const destinations: [RegExp, AppView][] = [
    [/^(?:open|go to|show) (?:my )?(sources|archive|imports?)$/, 'sources'],
    [/^(?:open|go to|show) (?:the )?(?:organizer|organize|hubs|suggestions)$/, 'organize'],
    [/^(?:open|go to|show) (?:the )?(?:brain|home|map)$/, 'home'],
    [/^(?:open|go to|show) (?:my )?projects$/, 'projects'],
    [/^(?:open|go to|show) (?:my )?memories$/, 'memories'],
  ];
  for (const [match, view] of destinations) if (match.test(text)) return { view };
  const range = period(text.replace(/\bmay (?=i |we |you |they |have |be )/g, ''), now);
  const scope: Partial<Scope> = { ...range };
  if (/\b(updated|edited|modified)\b/.test(text)) scope.moment = 'modified';
  if (/\bcreated\b/.test(text)) scope.moment = 'created';
  const names = (key: 'project' | 'assistant') =>
    Array.from(new Set(items.map((i) => i[key])))
      .filter((v): v is string => !!v && v.length > 1)
      .sort((a, b) => b.length - a.length);
  for (const key of ['project', 'assistant'] as const) {
    const v = names(key).find((name) => {
      const escaped = name.replace(/[.*+?^$(){}|[\]\\]/g, '\\$&');
      return new RegExp('(?:^|\\s)' + escaped + '(?=[\\s.,?!]|$)', 'i').test(text);
    });
    if (v) {
      scope.axis = key;
      scope.value = v;
      break;
    }
  }
  const tag = text.match(/#([\w/-]+)/)?.[1];
  if (tag) {
    scope.axis = 'tag';
    scope.value = tag;
  }
  const axes = [...text.matchAll(/\b(project|month|tag|assistant|folder|kind|day|year|topic)s?\b/g)].map(
    (m) => m[1] as Axis,
  );
  if (
    (/\b(?:table|chart|heatmap|bars|plot)\b/.test(text) &&
      /^(?:please |can you )?(show|make|create|plot|draw|open|build|chart|table|heatmap|graph|give)/.test(
        text,
      )) ||
    (axes.length >= 2 && text.includes(' by '))
  ) {
    return {
      panel: 'table',
      rows: axes[0] ?? 'project',
      columns: axes[1] ?? 'month',
      scope,
      chart: text.includes('heatmap') ? 'Heatmap' : /chart|bars|plot/.test(text) ? 'Bars' : 'Table',
    };
  }
  if (
    /^(?:please |can you )?(open|show|go to|display|view|timeline|waves|compare|highlight|map|find|light up|see)/.test(
      text,
    )
  ) {
    if (/\btimeline\b/.test(text)) return { panel: 'timeline', scope };
    if (/\b(waves?|trends?)\b/.test(text)) return { panel: 'waves', scope, rows: axes[0] ?? 'topic' };
    if (/\binsights\b/.test(text)) return { panel: 'projects', scope };
    if (/highlight|on (?:the )?(?:brain|map)|^map |light up/.test(text)) {
      const query = input
        .replace(/^(?:please )?(?:show|highlight|map|light up|find)\s+(?:me\s+)?/i, '')
        .replace(/\s+on (?:the )?(?:brain|map).*$/i, '')
        .replace(/^(?:all )?(?:notes|memories)(?: (?:about|for|on))?\s*/i, '')
        .trim();
      return { panel: 'ask', scope, map: true, query };
    }
  }
  return { panel: 'ask', query: input.trim(), scope: range ? scope : undefined };
}

export function series(
  items: RecordItem[],
  row: Axis,
  col: Axis,
  clock: Moment,
  topics: Map<string, string[]>,
) {
  const columns = new Set<string>();
  const cells = new Map<string, Map<string, RecordItem[]>>();
  for (const item of items) {
    const rows = values(item, row, clock, topics);
    const cols = values(item, col, clock, topics);
    for (const r of rows) {
      const group = cells.get(r) ?? new Map<string, RecordItem[]>();
      cells.set(r, group);
      for (const c of cols) {
        columns.add(c);
        if (!group.has(c)) group.set(c, []);
        group.get(c)!.push(item);
      }
    }
  }
  return { rows: [...cells.keys()].sort(), columns: [...columns].sort(), cells };
}
