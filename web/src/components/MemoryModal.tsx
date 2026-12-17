import { Plus, X } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { Importance, MemoryKind, SaveMemoryPayload } from '../types';
import { usePanelFocus } from './usePanelFocus';

interface MemoryModalProps {
  open: boolean;
  saving: boolean;
  defaultProject: string;
  assistants: string[];
  onClose: () => void;
  onSubmit: (payload: SaveMemoryPayload) => Promise<void>;
}

export function MemoryModal({
  open,
  saving,
  defaultProject,
  assistants,
  onClose,
  onSubmit,
}: MemoryModalProps) {
  const modal = usePanelFocus<HTMLDivElement>(open);
  const [title, setTitle] = useState('');
  const [type, setType] = useState<MemoryKind>('core');
  const [importance, setImportance] = useState<Importance>('medium');
  const [project, setProject] = useState('');
  const [assistant, setAssistant] = useState('');
  const [tags, setTags] = useState('');
  const [links, setLinks] = useState('');
  const [content, setContent] = useState('');

  useEffect(() => {
    if (!open) return;
    setProject(defaultProject);
    setAssistant((prev) => prev || assistants[0] || 'Antigravity');
  }, [open, defaultProject, assistants]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [open, onClose]);

  const parseCsv = (raw: string) =>
    raw
      .split(',')
      .map((s) => s.trim())
      .filter(Boolean);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!title.trim() || !content.trim()) return;
    await onSubmit({
      title: title.trim(),
      content: content.trim(),
      type,
      importance,
      tags: parseCsv(tags),
      links: parseCsv(links),
      project: project.trim() || null,
      assistant: assistant.trim() || null,
    });
    setTitle('');
    setTags('');
    setLinks('');
    setContent('');
  };

  return (
    <>
      <div
        className={`overlay-backdrop ${open ? 'open' : ''}`}
        onClick={onClose}
        aria-hidden={!open}
      />
      <div className="modal-container" ref={modal} tabIndex={-1}>
        <div
          className={`modal-card ${open ? 'open' : ''}`}
          role="dialog"
          aria-modal="true"
          aria-label="Create New Memory"
        >
          <div className="drawer-head">
            <div>
              <h2 className="view-title" style={{ fontSize: 19 }}>
                New Memory
              </h2>
              <p className="view-subtitle">
                Record a durable fact, project entity, or episodic session handoff.
              </p>
            </div>
            <button
              type="button"
              className="btn btn-icon"
              onClick={onClose}
              aria-label="Close modal"
            >
              <X size={16} />
            </button>
          </div>

          <form onSubmit={handleSubmit} style={{ padding: '18px 22px', display: 'flex', flexDirection: 'column', gap: 14 }}>
            <div>
              <label className="field-label" htmlFor="new-mem-title">
                Topic / Title
              </label>
              <input
                id="new-mem-title"
                className="input"
                required
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                placeholder="e.g. Neural Cortex UI Architecture"
              />
            </div>

            <div className="form-grid">
              <div>
                <label className="field-label" htmlFor="new-mem-type">
                  Type
                </label>
                <select
                  id="new-mem-type"
                  className="select"
                  value={type}
                  onChange={(e) => setType(e.target.value as MemoryKind)}
                >
                  <option value="core">core</option>
                  <option value="entity">entity</option>
                  <option value="episodic">episodic</option>
                </select>
              </div>

              <div>
                <label className="field-label" htmlFor="new-mem-importance">
                  Importance
                </label>
                <select
                  id="new-mem-importance"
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
                <label className="field-label" htmlFor="new-mem-project">
                  Project
                </label>
                <input
                  id="new-mem-project"
                  className="input"
                  value={project}
                  onChange={(e) => setProject(e.target.value)}
                  placeholder="Optional project"
                />
              </div>

              <div>
                <label className="field-label" htmlFor="new-mem-assistant">
                  Assistant
                </label>
                <input
                  id="new-mem-assistant"
                  className="input"
                  value={assistant}
                  onChange={(e) => setAssistant(e.target.value)}
                  placeholder="Antigravity"
                />
              </div>

              <div>
                <label className="field-label" htmlFor="new-mem-tags">
                  Tags (comma separated)
                </label>
                <input
                  id="new-mem-tags"
                  className="input"
                  value={tags}
                  onChange={(e) => setTags(e.target.value)}
                  placeholder="active, design, api"
                />
              </div>

              <div>
                <label className="field-label" htmlFor="new-mem-links">
                  Links (comma separated)
                </label>
                <input
                  id="new-mem-links"
                  className="input"
                  value={links}
                  onChange={(e) => setLinks(e.target.value)}
                  placeholder="Projects.md"
                />
              </div>
            </div>

            <div>
              <label className="field-label" htmlFor="new-mem-content">
                Markdown Content
              </label>
              <textarea
                id="new-mem-content"
                className="textarea"
                required
                value={content}
                onChange={(e) => setContent(e.target.value)}
                placeholder="Write concise facts, decisions, or handoff context..."
              />
            </div>

            <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 10, paddingTop: 4 }}>
              <button type="button" className="btn" onClick={onClose}>
                Cancel
              </button>
              <button
                type="submit"
                className="btn btn-primary"
                disabled={saving || !title.trim() || !content.trim()}
              >
                <Plus size={14} />
                <span>{saving ? 'Saving...' : 'Save Memory'}</span>
              </button>
            </div>
          </form>
        </div>
      </div>
    </>
  );
}
