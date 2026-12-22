import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { FileUp, History, RefreshCw, RotateCcw, Trash2, X } from 'lucide-react';
import type { MemoryNode, VersionList } from '../types';
import { api } from '../api/client';
import '../styles/history.css';

interface PanelProps {
  onClose: () => void;
  title: string;
  busy?: boolean;
  children: ReactNode;
  compact?: boolean;
}

function Panel({ title, onClose, busy, compact, children }: PanelProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  useLayoutEffect(() => {
    const panel = dialog.current!;
    panel.showModal();
    return () => panel.close();
  }, []);
  return (
    <dialog className="history-dialog" ref={dialog} data-compact={compact} aria-labelledby="history-title"
      onCancel={e => { e.preventDefault(); if (!busy) onClose(); }}>
      <header>
        {title === 'Import' ? <FileUp size={20} /> : <History size={20} />}
        <h2 id="history-title">{title}</h2>
        <button className="bar-icon" onClick={onClose} disabled={busy} aria-label={'Close ' + title}>
          <X size={18} />
        </button>
      </header>
      {children}
    </dialog>
  );
}

export function DesktopNotice({ importing, desktop, onSwitch, onClose }: {
  importing: boolean; desktop: boolean; onSwitch?: () => void; onClose: () => void;
}) {
  return (
    <Panel title={importing ? 'Import' : 'Version history'} onClose={onClose} compact>
      <section>
        <h3>{desktop ? 'Import into shared memory' : 'Open Aion Desktop'}</h3>
        <p>{desktop ? 'The Starter vault is for practice. Switch to Shared to preview a file and approve a fact.'
          : importing ? 'Open Home in the desktop app and choose Import in your Shared vault. Files are reviewed locally.'
          : 'Open Home in the desktop app and choose Version history to manage local copies of your notes.'}</p>
        {onSwitch && <button className="btn btn-primary" onClick={onSwitch}>Switch to Shared</button>}
      </section>
    </Panel>
  );
}

interface HistoryProps {
  nodes: MemoryNode[];
  path?: string;
  enabled: boolean;
  onEnabled: (enabled: boolean) => void;
  onRestored: (path: string) => void;
  onClose: () => void;
}

const formatDate = (iso: string) => new Date(iso).toLocaleString(undefined, {
  dateStyle: 'medium', timeStyle: 'medium',
});
const message = (error: unknown) => error instanceof Error ? error.message : 'Unable to load version history.';

function splitNote(markdown: string) {
  const header = /^---\r?\n[\s\S]*?\r?\n---(?:\r?\n|$)/.exec(markdown)?.[0] ?? '';
  return { header, text: markdown.slice(header.length).replace(/^\s*\n/, '') };
}

export function HistoryDialog({ nodes, path, enabled, onEnabled, onRestored, onClose }: HistoryProps) {
  const [query, setQuery] = useState('');
  const [choice, setChoice] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const matches = path ? [] : nodes.filter(node =>
    (node.title + ' ' + node.path).toLowerCase().includes(query.trim().toLowerCase()));
  const selected = path || matches.find(node => node.path === choice)?.path || matches[0]?.path;
  const [refresh, setRefresh] = useState(0);

  async function toggle() {
    setBusy(true);
    setError('');
    try {
      const setting = await api.setHistory(!enabled);
      onEnabled(setting.enabled);
    } catch (err) {
      setError(message(err));
    } finally {
      setBusy(false);
    }
  }
  return (
    <Panel title="Version history" onClose={onClose} busy={busy} compact={!enabled}>
      <section className="history-setting">
        <div>
          <h3>Keep previous versions</h3>
          <p id="history-info">Aion stores up to 20 versions (4 MiB per note) on this device, unencrypted.
            Turning this off keeps existing copies.</p>
        </div>
        <button className="motion-switch" role="switch" aria-label="Keep previous versions"
          aria-describedby="history-info" aria-checked={enabled} onClick={toggle} disabled={busy} />
      </section>
      {error && <p role="alert">{error}</p>}
      {!enabled ? (
        <section><h3>History is off for this vault</h3>
          <p>Turn it on to save a copy each time Aion replaces a note, or to access earlier copies.</p>
        </section>
      ) : (
        <section>
          <div className="history-picker">
            {path ? <strong>{nodes.find(node => node.path === path)?.title || path}</strong> : (
              <>
                {nodes.length > 8 && <input className="input" type="search" placeholder="Find a note"
                  aria-label="Find a note" value={query} disabled={busy} onChange={e => setQuery(e.target.value)} />}
                <select className="select" aria-label="Memory" value={selected ?? ''} disabled={busy || !selected}
                  onChange={e => setChoice(e.target.value)}>
                  {!selected && <option value="">No matching notes</option>}
                  {matches.map(node => <option key={node.path} value={node.path}>{node.title} · {node.path}</option>)}
                </select>
              </>
            )}
            <button className="btn btn-icon" onClick={() => setRefresh(i => i + 1)}
              aria-label="Refresh versions" disabled={busy || !selected}><RefreshCw size={16} /></button>
          </div>
          {selected ? (
            <VersionReview key={selected + ':' + refresh} path={selected} onRestored={onRestored}
              busy={busy} setBusy={setBusy} onEnabled={onEnabled} />
          ) : <p>{nodes.length ? 'Try a different title or path.' : 'Create a memory to start tracking changes.'}</p>}
        </section>
      )}
    </Panel>
  );
}

function VersionReview({ path, onRestored, busy, setBusy, onEnabled }: {
  path: string; onRestored: (path: string) => void; busy: boolean;
  setBusy: (busy: boolean) => void; onEnabled: (enabled: boolean) => void;
}) {
  const [list, setList] = useState<VersionList>();
  const [revision, setRevision] = useState('');
  const [current, setCurrent] = useState('');
  const [previous, setPrevious] = useState<string>();
  const [confirm, setConfirm] = useState<'restore' | 'forget'>();
  const [error, setError] = useState('');
  const [forgot, setForgot] = useState(false);
  const [showProperties, setShowProperties] = useState(false);
  const cancel = useRef<HTMLButtonElement>(null);

  useLayoutEffect(() => {
    if (confirm) cancel.current?.focus();
  }, [confirm]);

  useEffect(() => {
    let stopped = false;
    async function load() {
      const result = await api.listVersions(path);
      if (stopped) return;
      if (!result.enabled) return onEnabled(false);
      const first = result.versions[0];
      if (first) {
        const note = await api.getMemoryNote(path);
        if (stopped) return;
        setCurrent(note.markdown);
        setRevision(first.revision);
      }
      setList(result);
    }
    void load().catch(err => { if (!stopped) setError(message(err)); });
    return () => { stopped = true; };
  }, [path, onEnabled]);

  useEffect(() => {
    if (!revision) return;
    let stopped = false;
    api.readVersion(path, revision).then(result => {
      if (!stopped) setPrevious(result.markdown);
    }).catch(err => { if (!stopped) setError(message(err)); });
    return () => { stopped = true; };
  }, [revision, path]);

  async function apply() {
    if (!confirm || !list?.expected || busy) return;
    setBusy(true);
    try {
      const expected = list.expected;
      if (confirm === 'restore') {
        await api.changeVersions({ action: 'restore', path, revision, expected });
        onRestored(path);
      } else {
        await api.changeVersions({ action: 'forget', path, expected });
        setList({ enabled: true, versions: [] });
        setForgot(true);
        setRevision('');
        setPrevious(undefined);
        setCurrent('');
      }
    } catch (err) {
      setError(message(err));
    } finally {
      setConfirm(undefined);
      setBusy(false);
    }
  }

  if (error) return <p role="alert">{error} Refresh versions and try again.</p>;
  if (!list) return <p role="status">Loading versions…</p>;
  if (!list.versions.length) return (
    <div className="history-empty" role="status">
      <History size={29} />
      <h3>{forgot ? 'Version history cleared' : 'No previous versions'}</h3>
      <p>{forgot ? 'Your current note is unchanged.' : 'The next time Aion edits this note, its current text will appear here.'}</p>
    </div>
  );
  const selected = list.versions.find(v => v.revision === revision)!;
  const before = splitNote(previous ?? '');
  const after = splitNote(current);
  const propertiesChanged = previous !== undefined && before.header !== after.header;
  return (
    <>
      <div className="history-options">
        <span>{propertiesChanged ? 'Properties changed' : 'Note comparison'}</span>
        <label><input type="checkbox" checked={showProperties}
          onChange={event => setShowProperties(event.target.checked)} /> Show properties</label>
      </div>
      <div className="history-compare">
        <div>
          <label>Previous version
            <select className="select" aria-label="Previous version" value={revision}
              disabled={busy || !!confirm} onChange={e => { setPrevious(undefined); setRevision(e.target.value); }}>
              {list.versions.map(v => <option key={v.revision} value={v.revision}>
                {formatDate(v.saved_at)} · {v.bytes.toLocaleString()} B
              </option>)}
            </select>
          </label>
          <pre key={revision} tabIndex={0}>{previous === undefined ? 'Loading version…'
            : showProperties ? previous : before.text}</pre>
        </div>
        <div><h3>Current note</h3><pre key={revision} tabIndex={0}>{showProperties ? current : after.text}</pre></div>
      </div>
      {confirm ? (
        <div className="history-confirm" role="alert">
          <p>{confirm === 'restore'
            ? 'Replace this note with the version from ' + formatDate(selected.saved_at) + '? Aion will keep a copy of the current note.'
            : 'Permanently delete all previous versions of this note? The current note will stay. This cannot be undone.'}</p>
          <div className="history-actions">
            <button className="btn" ref={cancel} disabled={busy} onClick={() => setConfirm(undefined)}>Cancel</button>
            <button className={'btn ' + (confirm === 'restore' ? 'btn-primary' : 'history-danger')}
              disabled={busy} onClick={apply}>{confirm === 'restore' ? 'Confirm restore' : 'Delete all versions'}</button>
          </div>
        </div>
      ) : (
        <div className="history-actions">
          <button className="btn history-danger" disabled={busy} onClick={() => setConfirm('forget')}>
            <Trash2 size={14} /> Clear history
          </button>
          <button className="btn btn-primary" disabled={busy || previous === undefined || previous === current}
            onClick={() => setConfirm('restore')}><RotateCcw size={14} /> Restore version</button>
        </div>
      )}
    </>
  );
}
