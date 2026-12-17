import { FolderGit2, Plus } from 'lucide-react';
import { useMemo } from 'react';
import type { MemorySummaryItem } from '../types';
import { formatRelativeTime } from '../utils/markdown';

interface ProjectsViewProps {
  memories: MemorySummaryItem[];
  onOpenNote: (path: string) => void;
  onQuickCreate: (projectOrTag: string) => void;
}

interface ProjectGroup {
  name: string;
  entities: MemorySummaryItem[];
  sessions: MemorySummaryItem[];
  lastUpdated: number;
}

export function ProjectsView({ memories, onOpenNote, onQuickCreate }: ProjectsViewProps) {
  const groups = useMemo<ProjectGroup[]>(() => {
    const map = new Map<string, ProjectGroup>();

    const ensure = (key: string) => {
      let existing = map.get(key);
      if (!existing) {
        existing = { name: key, entities: [], sessions: [], lastUpdated: 0 };
        map.set(key, existing);
      }
      return existing;
    };

    for (const item of memories) {
      const keys = new Set<string>();
      if (item.project) keys.add(item.project);
      if (item.metadata.type === 'entity') {
        for (const tag of item.metadata.tags) {
          if (tag !== 'active') keys.add(tag);
        }
        if (keys.size === 0) keys.add(item.display_title || item.title);
      }

      if (keys.size === 0 && item.metadata.type === 'episodic') {
        for (const tag of item.metadata.tags) {
          if (tag !== 'active' && tag !== 'session' && tag !== 'handoff') {
            keys.add(tag);
          }
        }
      }

      for (const key of keys) {
        const group = ensure(key);
        if (item.metadata.type === 'episodic') {
          group.sessions.push(item);
        } else {
          group.entities.push(item);
        }
        group.lastUpdated = Math.max(group.lastUpdated, item.mtime || 0);
      }
    }

    return Array.from(map.values())
      .filter((g) => g.entities.length > 0 || g.sessions.length > 0)
      .sort((a, b) => b.lastUpdated - a.lastUpdated);
  }, [memories]);

  return (
    <section aria-label="Projects and Active Entities">
      <div className="view-header">
        <div>
          <h1 className="view-title">Active Projects</h1>
          <p className="view-subtitle">
            Entities grouped by project tag alongside linked episodic session handoffs.
          </p>
        </div>
        <button
          type="button"
          className="btn btn-primary"
          onClick={() => onQuickCreate('')}
        >
          <Plus size={14} />
          <span>New Project Note</span>
        </button>
      </div>

      {groups.length === 0 ? (
        <div className="panel empty-state">
          No project-tagged entities or sessions found yet. Tag a memory with a project name to organize it here.
        </div>
      ) : (
        <div className="cards-grid">
          {groups.map((group, idx) => (
            <div
              key={group.name}
              className="memory-card"
              style={{ ['--stagger' as string]: Math.min(idx, 12), cursor: 'default' }}
            >
              <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
                <div className="lobe-card-head">
                  <div className="lobe-label-group">
                    <FolderGit2 size={16} color="#c792ff" />
                    <span className="lobe-title">{group.name}</span>
                  </div>
                  <button
                    type="button"
                    className="btn btn-ghost"
                    style={{ height: 28, padding: '0 9px', fontSize: 11.5 }}
                    onClick={() => onQuickCreate(group.name)}
                  >
                    <Plus size={12} />
                    <span>Add</span>
                  </button>
                </div>

                {group.entities.length > 0 && (
                  <div className="lobe-preview-list">
                    {group.entities.slice(0, 3).map((entity) => (
                      <button
                        key={entity.path}
                        type="button"
                        className="memory-row"
                        style={{ padding: '7px 9px' }}
                        onClick={() => onOpenNote(entity.path)}
                      >
                        <span className="memory-row-title" style={{ fontSize: 12.5 }}>
                          {entity.display_title || entity.title}
                        </span>
                        <span className={`kind-pill ${entity.metadata.type}`}>
                          {entity.metadata.type}
                        </span>
                      </button>
                    ))}
                  </div>
                )}

                {group.sessions.length > 0 && (
                  <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
                    <span className="panel-meta">Linked Sessions ({group.sessions.length})</span>
                    {group.sessions.slice(0, 2).map((session) => (
                      <button
                        key={session.path}
                        type="button"
                        className="memory-row"
                        style={{ padding: '6px 9px' }}
                        onClick={() => onOpenNote(session.path)}
                      >
                        <span className="memory-row-title" style={{ fontSize: 12 }}>
                          {session.display_title || session.title}
                        </span>
                        <span className="kind-pill episodic">session</span>
                      </button>
                    ))}
                  </div>
                )}
              </div>

              <div className="memory-card-foot">
                <span>
                  {group.entities.length} notes · {group.sessions.length} sessions
                </span>
                <span>{formatRelativeTime(group.lastUpdated)}</span>
              </div>
            </div>
          ))}
        </div>
      )}
    </section>
  );
}
