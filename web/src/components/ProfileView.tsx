import { Eye, FileText, Pencil, Save } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import type { OverviewItem, VaultMode } from '../types';
import { formatRelativeTime, renderMarkdownHtml } from '../utils/markdown';

interface ProfileViewProps {
  mode: VaultMode;
  canSwitchToShared: boolean;
  overviews: OverviewItem[];
  loading: boolean;
  saving: boolean;
  onSwitchToShared: () => void;
  onSaveOverview: (name: string, content: string) => Promise<void>;
}

const PREFERRED_ORDER = [
  'About Me.md',
  'Rules & Instructions.md',
  'Projects.md',
  'Decisions & Lessons.md',
  'Mistakes & Corrections.md',
  'Session History.md',
  'Memory Index.md',
];

export function ProfileView({
  mode,
  canSwitchToShared,
  overviews,
  loading,
  saving,
  onSwitchToShared,
  onSaveOverview,
}: ProfileViewProps) {
  const ordered = useMemo(() => {
    return [...overviews].sort((a, b) => {
      const ia = PREFERRED_ORDER.indexOf(a.name);
      const ib = PREFERRED_ORDER.indexOf(b.name);
      if (ia !== -1 && ib !== -1) return ia - ib;
      if (ia !== -1) return -1;
      if (ib !== -1) return 1;
      return a.name.localeCompare(b.name);
    });
  }, [overviews]);

  const [selectedName, setSelectedName] = useState<string>('');
  const [draft, setDraft] = useState<string>('');
  const [previewMode, setPreviewMode] = useState<boolean>(false);

  useEffect(() => {
    if (ordered.length === 0) {
      setSelectedName('');
      setDraft('');
      return;
    }
    const existing = ordered.find((o) => o.name === selectedName) ?? ordered[0];
    if (existing.name !== selectedName) {
      setSelectedName(existing.name);
      setDraft(existing.content);
    }
  }, [ordered, selectedName]);

  const activeDoc = ordered.find((o) => o.name === selectedName) ?? null;
  const isDirty = activeDoc ? draft !== activeDoc.content : false;

  const handleSelect = (item: OverviewItem) => {
    setSelectedName(item.name);
    setDraft(item.content);
  };

  const handleSave = async () => {
    if (!activeDoc) return;
    await onSaveOverview(activeDoc.name, draft);
  };

  return (
    <section aria-label="Profile and Rules">
      <div className="view-header">
        <div>
          <h1 className="view-title">Profile &amp; Rules</h1>
          <p className="view-subtitle">
            Edit durable identity, instructions, project indexes, and shared vault overviews.
          </p>
        </div>
        {activeDoc && (
          <span className="panel-meta">
            Updated {formatRelativeTime(activeDoc.updated)}
          </span>
        )}
      </div>

      {mode === 'standalone' && (
        <div className="notice-banner">
          <div>
            <strong style={{ color: 'var(--amber)' }}>Starter Vault active.</strong>{' '}
            <span style={{ color: 'var(--text-secondary)' }}>
              Shared overview documents live in Shared AI Memory.
            </span>
          </div>
          {canSwitchToShared && (
            <button type="button" className="btn btn-primary" onClick={onSwitchToShared}>
              Switch to Shared AI Memory
            </button>
          )}
        </div>
      )}

      {ordered.length === 0 ? (
        <div className="panel empty-state">
          {loading
            ? 'Loading overview documents...'
            : 'No overview markdown files are available in this vault mode.'}
        </div>
      ) : (
        <div className="profile-layout">
          <select className="select compact-select" aria-label="Overview file" value={selectedName}
            onChange={(event) => {
              const file = ordered.find((doc) => doc.name === event.target.value);
              if (file) handleSelect(file);
            }}>
            {ordered.map((item) => <option key={item.name} value={item.name}>{item.title || item.name}</option>)}
          </select>
          <aside className="overview-sidebar" aria-label="Overview files">
            {ordered.map((item) => {
              const active = item.name === selectedName;
              return (
                <button
                  key={item.name}
                  type="button"
                  className={`overview-nav-btn ${active ? 'active' : ''}`}
                  onClick={() => handleSelect(item)}
                >
                  <span style={{ display: 'flex', alignItems: 'center', gap: 8, minWidth: 0 }}>
                    <FileText size={14} style={{ flexShrink: 0 }} />
                    <span
                      style={{
                        overflow: 'hidden',
                        textOverflow: 'ellipsis',
                        whiteSpace: 'nowrap',
                      }}
                    >
                      {item.title || item.name}
                    </span>
                  </span>
                </button>
              );
            })}
          </aside>

          <div className="editor-shell">
            <div className="editor-toolbar">
              <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                <span className="editor-filename">
                  {activeDoc?.name}
                </span>
                {isDirty && (
                  <span className="importance-pill high">Unsaved changes</span>
                )}
              </div>

              <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                <div className="filter-pill-group">
                  <button
                    type="button"
                    className={`filter-pill ${!previewMode ? 'active' : ''}`}
                    onClick={() => setPreviewMode(false)}
                  >
                    <span style={{ display: 'inline-flex', alignItems: 'center', gap: 5 }}>
                      <Pencil size={12} />
                      Edit
                    </span>
                  </button>
                  <button
                    type="button"
                    className={`filter-pill ${previewMode ? 'active' : ''}`}
                    onClick={() => setPreviewMode(true)}
                  >
                    <span style={{ display: 'inline-flex', alignItems: 'center', gap: 5 }}>
                      <Eye size={12} />
                      Preview
                    </span>
                  </button>
                </div>

                <button
                  type="button"
                  className="btn btn-primary"
                  disabled={saving || !isDirty}
                  onClick={handleSave}
                >
                  <Save size={14} />
                  <span>{saving ? 'Saving...' : 'Save'}</span>
                </button>
              </div>
            </div>

            <div className="editor-body">
              {previewMode ? (
                <div
                  className="md-body"
                  dangerouslySetInnerHTML={{ __html: renderMarkdownHtml(draft) }}
                />
              ) : (
                <textarea
                  className="textarea"
                  aria-label={activeDoc?.name || 'Overview document'}
                  value={draft}
                  onChange={(e) => setDraft(e.target.value)}
                  spellCheck={false}
                />
              )}
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
