import { Folder, Plus } from 'lucide-react';
import { useMemo, useState } from 'react';
import type { MemorySummaryItem } from '../types';
import { NoteList } from './NoteList';
import { TeamProjects } from './TeamProjects';

interface ProjectsViewProps {
  memories: MemorySummaryItem[];
  onOpenNote: (path: string) => void;
  onQuickCreate: (projectOrTag: string) => void;
}

function groupNotes(memories: MemorySummaryItem[]) {
  const groups = new Map<string, MemorySummaryItem[]>();
  for (const note of memories) {
    const keys = new Set<string>();
    if (note.project) keys.add(note.project);
    else if (note.metadata.type === 'entity' || note.metadata.type === 'episodic') {
      for (const tag of note.metadata.tags) {
        if (!['active', 'session', 'handoff'].includes(tag)) keys.add(tag);
      }
      if (note.metadata.type === 'entity' && !keys.size) keys.add(note.display_title || note.title);
    }
    for (const key of keys) {
      if (!groups.has(key)) groups.set(key, []);
      groups.get(key)!.push(note);
    }
  }
  return groups;
}

export function ProjectsView({ memories, onOpenNote, onQuickCreate }: ProjectsViewProps) {
  const groups = useMemo(() => groupNotes(memories), [memories]);
  const [selected, setSelected] = useState('');
  const names = [...groups.keys()];
  const current = groups.has(selected) ? selected : names[0];
  const items = groups.get(current);
  return (
    <section aria-label="Projects and active entities">
      <div className="view-header">
        <div>
          <h1 className="view-title">Projects</h1>
          <p className="view-subtitle">Notes and session handoffs by project.</p>
        </div>
        <button type="button" className="btn btn-primary" onClick={() => onQuickCreate(current ?? '')}>
          <Plus size={14} />
          <span>Add project note</span>
        </button>
      </div>
      <TeamProjects />
      {!items ? (
        <div className="panel empty-state">Add a project name to a note to see it here.</div>
      ) : (
        <div className="profile-layout project-browser">
          <aside className="overview-sidebar" aria-label="Project list">
            {names.map((name) => (
              <button key={name} type="button" className={`overview-nav-btn ${current === name ? 'active' : ''}`}
                aria-pressed={current === name} onClick={() => setSelected(name)}>
                <Folder size={15} />{name}<span>{groups.get(name)?.length}</span>
              </button>
            ))}
          </aside>
          <select className="select compact-select" value={current} aria-label="Project"
            onChange={(event) => setSelected(event.target.value)}>
            {names.map((name) => <option key={name} value={name}>{name} ({groups.get(name)?.length})</option>)}
          </select>
          <NoteList key={current} items={items} onOpenNote={onOpenNote} />
        </div>
      )}
    </section>
  );
}
