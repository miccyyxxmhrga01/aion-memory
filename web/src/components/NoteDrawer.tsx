import { Eye, History, Pencil, Save, X } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { Importance, MemoryNote, SaveMemoryPayload } from '../types';
import { renderMarkdownHtml } from '../utils/markdown';
import { usePanelFocus } from './usePanelFocus';
import { Connections } from './Connections';

interface NoteDrawerProps {
  open: boolean;
  note: MemoryNote | null;
  loading: boolean;
  saving: boolean;
  assistants: string[];
  onClose: () => void;
  onHistory: (path: string) => void;
  onOpen: (path:string, line?:number, turn?:string)=>void;
  line?: number;
  onSaveMemory: (payload: SaveMemoryPayload) => Promise<void>;
  onSaveOverview: (name: string, content: string) => Promise<void>;
}

function CitedText({ text, open }: { text: string; open: NoteDrawerProps['onOpen'] }) {
  const references: { path: string; line: number; turn: string }[] = [];
  const body = text.replace(
    /^\[Source · line (\d+)\]\(#sources\/([a-f0-9]{32})\/([a-f0-9]{32})\/\1\)\r?$/gm,
    (_, n, id, turn) => {
      references.push({ path: 'source:' + id, line: Number(n), turn });
      return '';
    },
  );
  return <>
    <div className="md-body" dangerouslySetInnerHTML={{ __html: renderMarkdownHtml(body) }} />
    {references.map(({ path, line, turn }, i) => (
      <button key={i} className="btn btn-ghost" onClick={() => open(path, line, turn)}>
        Source {i + 1} · line {line}
      </button>
    ))}
  </>;
}

export function NoteDrawer({
  open,
  note,
  loading,
  saving,
  assistants,
  onClose,
  onHistory,
  onOpen, line,
  onSaveMemory,
  onSaveOverview,
}: NoteDrawerProps) {
  const drawer = usePanelFocus<HTMLElement>(open);
  const [editing, setEditing] = useState(false);
  const [content, setContent] = useState('');
  const [importance, setImportance] = useState<Importance>('medium');
  const [tagsInput, setTagsInput] = useState('');
  const [linksInput, setLinksInput] = useState('');
  const [project, setProject] = useState('');
  const [assistant, setAssistant] = useState('');

  useEffect(() => {
    if (!note) {
      setEditing(false);
      return;
    }
    setEditing(false);
    setContent(note.content || '');
    setImportance(note.metadata.importance || 'medium');
    setTagsInput((note.metadata.tags || []).join(', '));
    setLinksInput('');
    setProject(note.project || '');
    setAssistant(note.updated_by || note.assistant || assistants[0] || '');
  }, [note, assistants]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !document.querySelector('dialog[open]')) onClose();
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [open, onClose]);

  const parseCsv = (raw: string) =>
    raw
      .split(',')
      .map((s) => s.trim())
      .filter(Boolean);

  const handleSave = async () => {
    if (!note) return;
    if (note.is_overview) {
      const overviewName = note.path.split('/').pop() || note.title;
      await onSaveOverview(overviewName, content);
      setEditing(false);
      return;
    }

    await onSaveMemory({
      title: note.title,
      content,
      type: note.metadata.type,
      importance,
      tags: parseCsv(tagsInput),
      links: parseCsv(linksInput),
      project: project.trim() || null,
      assistant: assistant.trim() || null,
    });
    setEditing(false);
  };

  return (
    <>
      <div
        className={`overlay-backdrop ${open ? 'open' : ''}`}
        onClick={onClose}
        aria-hidden={!open}
      />
      <aside
        ref={drawer}
        tabIndex={-1}
        className={`drawer-panel ${open ? 'open' : ''}`}
        role="dialog"
        aria-modal="true"
        aria-label={open && note ? note.display_title || note.title : 'Memory Note'}
      >
        <div className="drawer-head">
          <div style={{ minWidth: 0, flex: 1 }}>
            <div className="memory-row-top" style={{ marginBottom: 6 }}>
              {note && (
                <>
                  <span className={`kind-pill ${note.metadata.type}`}>
                    {note.metadata.type}
                  </span>
                  {note.assistant && (
                    <span className="assistant-pill">{note.assistant}</span>
                  )}
                  {note.metadata.importance === 'high' && (
                    <span className="importance-pill high">high</span>
                  )}
                </>
              )}
            </div>
            <h2 className="view-title" style={{ fontSize: 19 }}>
              {loading ? 'Loading note...' : note?.display_title || note?.title || 'Note'}
            </h2>
            {note && (
              <div
                style={{
                  fontFamily: 'var(--font-mono)',
                  fontSize: 11,
                  color: 'var(--text-muted)',
                  marginTop: 4,
                  wordBreak: 'break-all',
                }}
              >
                {note.path}
              </div>
            )}
          </div>

          <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
            {note && (
              <button
                type="button"
                className="btn"
                onClick={() => setEditing((v) => !v)}
              >
                {editing ? <Eye size={14} /> : <Pencil size={14} />}
                <span>{editing ? 'Read' : 'Edit'}</span>
              </button>
            )}
            <button
              type="button"
              className="btn btn-icon"
              onClick={onClose}
              aria-label="Close drawer"
            >
              <X size={16} />
            </button>
          </div>
        </div>

        <div className="drawer-body" key={note?.path}>
          {loading ? (
            <div className="empty-state">Fetching memory note...</div>
          ) : !note ? (
            <div className="empty-state">Select a memory to inspect its full content.</div>
          ) : editing ? (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
              {!note.is_overview && (
                <div className="form-grid">
                  <div>
                    <label className="field-label" htmlFor="drawer-importance">
                      Importance
                    </label>
                    <select
                      id="drawer-importance"
                      className="select"
                      value={importance}
                      onChange={(e) => setImportance(e.target.value as Importance)}
                    >
                      <option value="high">high</option>
                      <option value="medium">medium</option>
                      <option value="low">low</option>
                    </select>
                  </div>

                  <div>
                    <label className="field-label" htmlFor="drawer-assistant">
                      Assistant
                    </label>
                    <input
                      id="drawer-assistant"
                      className="input"
                      value={assistant}
                      onChange={(e) => setAssistant(e.target.value)}
                      placeholder="Antigravity"
                    />
                  </div>

                  <div>
                    <label className="field-label" htmlFor="drawer-project">
                      Project
                    </label>
                    <input
                      id="drawer-project"
                      className="input"
                      value={project}
                      onChange={(e) => setProject(e.target.value)}
                      placeholder="Optional project name"
                    />
                  </div>

                  <div>
                    <label className="field-label" htmlFor="drawer-tags">
                      Tags (comma separated)
                    </label>
                    <input
                      id="drawer-tags"
                      className="input"
                      value={tagsInput}
                      onChange={(e) => setTagsInput(e.target.value)}
                      placeholder="active, frontend, architecture"
                    />
                  </div>

                  <div style={{ gridColumn: '1 / -1' }}>
                    <label className="field-label" htmlFor="drawer-links">
                      Links (optional note titles or paths, comma separated)
                    </label>
                    <input
                      id="drawer-links"
                      className="input"
                      value={linksInput}
                      onChange={(e) => setLinksInput(e.target.value)}
                      placeholder="Projects.md, Memories/..."
                    />
                  </div>
                </div>
              )}

              <div>
                <label className="field-label" htmlFor="drawer-content">
                  Markdown Content
                </label>
                <textarea
                  id="drawer-content"
                  className="textarea"
                  style={{ minHeight: 320 }}
                  value={content}
                  onChange={(e) => setContent(e.target.value)}
                  spellCheck={false}
                />
              </div>
            </div>
          ) : (
            <div>
              {line && <blockquote className="lens-quote"><small>Source · line {line}</small>
                {note.markdown.split(/\r?\n/)[line-1] || 'The cited line has changed.'}</blockquote>}
              {note.metadata.tags.length > 0 && (
                <div className="lobe-pill-row" style={{ marginBottom: 14 }}>
                  {note.metadata.tags.map((tag) => (
                    <span key={tag} className="tag-chip">
                      #{tag}
                    </span>
                  ))}
                </div>
              )}
              <CitedText text={note.content || note.markdown} open={onOpen} />
              {!note.is_overview && <Connections path={note.path} open={onOpen}
                link={p=>{setLinksInput(p);setEditing(true);}}/>}
            </div>
          )}
        </div>

        {note && (
          <div className="drawer-foot">
            <span className="panel-meta">
              Created {note.metadata.created} · Updated {note.metadata.updated}
            </span>
            {!editing && !note.is_overview && (
              <button type="button" className="btn" aria-haspopup="dialog"
                disabled={loading || saving} onClick={() => onHistory(note.path)}>
                <History size={14} /> Version history
              </button>
            )}
            {editing && (
              <button
                type="button"
                className="btn btn-primary"
                disabled={saving}
                onClick={handleSave}
              >
                <Save size={14} />
                <span>{saving ? 'Saving...' : 'Save Changes'}</span>
              </button>
            )}
          </div>
        )}
      </aside>
    </>
  );
}
