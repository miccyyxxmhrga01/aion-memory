import { ArrowRight } from 'lucide-react';
import type { LobeId, MemorySummaryItem, OverviewItem, VaultStatus } from '../types';
import { formatRelativeTime } from '../utils/markdown';
import { Cortex3D } from './Cortex3D';

interface CortexHeroProps {
  status: VaultStatus | null;
  allMemories: MemorySummaryItem[];
  coreRules: MemorySummaryItem[];
  entityNotes: MemorySummaryItem[];
  overviews: OverviewItem[];
  activeLobe: LobeId;
  paused: boolean;
  onHoverLobe: (lobe: LobeId) => void;
  onOpenNote: (path: string) => void;
  onSwitchToShared: () => void;
  onNavigateCore: () => void;
  onNavigateRecent: () => void;
  onNavigateProjects: () => void;
  onNavigateProfile: () => void;
}

const TRACE_PATHS: Array<{
  lobe: 1 | 2 | 3 | 4;
  d: string;
  color: string;
  endX: number;
  endY: number;
  startX: number;
  startY: number;
}> = [
  {
    lobe: 1,
    d: 'M 336 184 L 404 184 L 444 222 L 510 222',
    color: '#67eef5',
    startX: 336,
    startY: 184,
    endX: 510,
    endY: 222,
  },
  {
    lobe: 2,
    d: 'M 336 318 L 404 318 L 444 280 L 510 280',
    color: '#6ba8ff',
    startX: 336,
    startY: 318,
    endX: 510,
    endY: 280,
  },
  {
    lobe: 3,
    d: 'M 864 184 L 796 184 L 756 222 L 690 222',
    color: '#c792ff',
    startX: 864,
    startY: 184,
    endX: 690,
    endY: 222,
  },
  {
    lobe: 4,
    d: 'M 864 318 L 796 318 L 756 280 L 690 280',
    color: '#ffb36b',
    startX: 864,
    startY: 318,
    endX: 690,
    endY: 280,
  },
];

const OVERVIEW_LABELS: Record<string, string> = {
  'About Me.md': 'About Me',
  'Rules & Instructions.md': 'Rules',
  'Projects.md': 'Projects',
  'Decisions & Lessons.md': 'Decisions',
  'Mistakes & Corrections.md': 'Lessons',
  'Session History.md': 'Sessions',
  'Memory Index.md': 'Index',
};

const OVERVIEW_ORDER = [
  'About Me.md',
  'Rules & Instructions.md',
  'Projects.md',
  'Decisions & Lessons.md',
  'Mistakes & Corrections.md',
  'Session History.md',
  'Memory Index.md',
];

function shortImportance(value: string): string {
  if (value === 'medium') return 'med';
  return value;
}

export function CortexHero({
  status,
  allMemories,
  coreRules,
  entityNotes,
  overviews,
  activeLobe,
  paused,
  onHoverLobe,
  onOpenNote,
  onSwitchToShared,
  onNavigateCore,
  onNavigateRecent,
  onNavigateProjects,
  onNavigateProfile,
}: CortexHeroProps) {
  const counts = status?.counts;
  const recentRows = allMemories.slice(0, 4);
  const coreRows = coreRules.slice(0, 4);
  const projectRows = entityNotes.slice(0, 4);

  const orderedOverviews = [...overviews]
    .sort((a, b) => {
      const ia = OVERVIEW_ORDER.indexOf(a.name);
      const ib = OVERVIEW_ORDER.indexOf(b.name);
      return (ia === -1 ? 99 : ia) - (ib === -1 ? 99 : ib);
    })
    .slice(0, 4);

  const handleLobeSelect = (lobe: LobeId) => {
    if (lobe === 1) onNavigateCore();
    else if (lobe === 2) onNavigateRecent();
    else if (lobe === 3) onNavigateProjects();
    else if (lobe === 4) onNavigateProfile();
  };

  return (
    <section className="hero-stage" aria-label="Aion Memory">
      <svg
        className="hero-circuit-svg"
        viewBox="0 0 1200 500"
        preserveAspectRatio="none"
        aria-hidden="true"
      >
        <defs>
          {TRACE_PATHS.map((trace) => (
            <linearGradient
              key={`grad-${trace.lobe}`}
              id={`trace-grad-${trace.lobe}`}
              gradientUnits="userSpaceOnUse"
              x1={trace.startX}
              y1={trace.startY}
              x2={trace.endX}
              y2={trace.endY}
            >
              <stop offset="0%" stopColor={trace.color} stopOpacity="0.15" />
              <stop offset="55%" stopColor={trace.color} stopOpacity="0.85" />
              <stop offset="100%" stopColor={trace.color} stopOpacity="0.35" />
            </linearGradient>
          ))}
        </defs>
        {TRACE_PATHS.map((trace) => {
          const isActive = activeLobe === trace.lobe;
          return (
            <g key={trace.lobe}>
              <path
                d={trace.d}
                stroke={`url(#trace-grad-${trace.lobe})`}
                className={`circuit-trace-base ${isActive ? 'active' : ''}`}
              />
              <path
                d={trace.d}
                stroke={trace.color}
                className={`circuit-trace-pulse ${isActive ? 'active' : ''}`}
              />
              <circle
                cx={trace.startX}
                cy={trace.startY}
                r={isActive ? 3.8 : 2.6}
                fill={trace.color}
                opacity={isActive ? 0.95 : 0.42}
              />
              <circle
                cx={trace.endX}
                cy={trace.endY}
                r={isActive ? 4.2 : 2.8}
                fill={trace.color}
                opacity={isActive ? 0.95 : 0.42}
              />
            </g>
          );
        })}
      </svg>

      <div className="hero-grid">
        {/* LEFT WING */}
        <div className="hero-wing">
          {/* Top-Left: Core */}
          <section
            className={`lobe-card ${activeLobe === 1 ? 'is-active' : ''}`}
            data-lobe="1"
            onMouseEnter={() => onHoverLobe(1)}
            onMouseLeave={() => onHoverLobe(0)}
          >
            <div className="lobe-card-head">
              <div className="lobe-label-group">
                <span className="lobe-node-dot" />
                <h2 className="lobe-title">Core</h2>
                <span className="lobe-count">{counts ? counts.core : coreRows.length}</span>
              </div>
              <button type="button" className="lobe-all-btn" onClick={onNavigateCore}>
                <span>All</span>
                <ArrowRight size={13} />
              </button>
            </div>
            <div className="lobe-meter" aria-hidden="true">
              <span
                className="lobe-meter-fill"
                style={{ width: `${Math.min(100, Math.max(18, (counts ? counts.core : coreRows.length) * 20))}%` }}
              />
            </div>

            <table className="glass-table" aria-label="Core memory">
              <tbody>
                {coreRows.length > 0 ? (
                  coreRows.map((rule) => (
                    <tr key={rule.path}>
                      <td colSpan={2}>
                        <button
                          type="button"
                          className="glass-row"
                          onClick={() => onOpenNote(rule.path)}
                        >
                          <span className="glass-row-name">
                            {rule.display_title || rule.title}
                          </span>
                          <span className="glass-row-meta">
                            {shortImportance(rule.metadata.importance)}
                          </span>
                        </button>
                      </td>
                    </tr>
                  ))
                ) : (
                  <tr>
                    <td colSpan={2} className="glass-empty">
                      No core notes yet
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </section>

          {/* Bottom-Left: Recent */}
          <section
            className={`lobe-card ${activeLobe === 2 ? 'is-active' : ''}`}
            data-lobe="2"
            onMouseEnter={() => onHoverLobe(2)}
            onMouseLeave={() => onHoverLobe(0)}
          >
            <div className="lobe-card-head">
              <div className="lobe-label-group">
                <span className="lobe-node-dot" />
                <h2 className="lobe-title">Recent</h2>
                <span className="lobe-count">{counts ? counts.total : recentRows.length}</span>
              </div>
              <button type="button" className="lobe-all-btn" onClick={onNavigateRecent}>
                <span>All</span>
                <ArrowRight size={13} />
              </button>
            </div>
            <div className="lobe-meter" aria-hidden="true">
              <span
                className="lobe-meter-fill"
                style={{ width: `${Math.min(100, Math.max(22, (counts ? counts.total : recentRows.length) * 14))}%` }}
              />
            </div>

            <table className="glass-table" aria-label="Recent memories">
              <tbody>
                {recentRows.length > 0 ? (
                  recentRows.map((item) => (
                    <tr key={item.path}>
                      <td colSpan={2}>
                        <button
                          type="button"
                          className="glass-row"
                          onClick={() => onOpenNote(item.path)}
                        >
                          <span className="glass-row-name">
                            {item.display_title || item.title}
                          </span>
                          <span className="glass-row-meta">
                            {item.assistant || formatRelativeTime(item.metadata.updated || item.mtime)}
                          </span>
                        </button>
                      </td>
                    </tr>
                  ))
                ) : (
                  <tr>
                    <td colSpan={2} className="glass-empty">
                      No memories yet
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </section>
        </div>

        {/* CENTER STAGE: PURE 3D CORTEX WITH ZERO TEXT */}
        <div className="hero-center">
          <Cortex3D activeLobe={activeLobe} paused={paused} onSelectLobe={handleLobeSelect} />
        </div>

        {/* RIGHT WING */}
        <div className="hero-wing">
          {/* Top-Right: Projects */}
          <section
            className={`lobe-card ${activeLobe === 3 ? 'is-active' : ''}`}
            data-lobe="3"
            onMouseEnter={() => onHoverLobe(3)}
            onMouseLeave={() => onHoverLobe(0)}
          >
            <div className="lobe-card-head">
              <div className="lobe-label-group">
                <span className="lobe-node-dot" />
                <h2 className="lobe-title">Projects</h2>
                <span className="lobe-count">{counts ? counts.entity : projectRows.length}</span>
              </div>
              <button type="button" className="lobe-all-btn" onClick={onNavigateProjects}>
                <span>All</span>
                <ArrowRight size={13} />
              </button>
            </div>
            <div className="lobe-meter" aria-hidden="true">
              <span
                className="lobe-meter-fill"
                style={{ width: `${Math.min(100, Math.max(18, (counts ? counts.entity : projectRows.length) * 24))}%` }}
              />
            </div>

            <table className="glass-table" aria-label="Projects">
              <tbody>
                {projectRows.length > 0 ? (
                  projectRows.map((item) => {
                    const tag = item.metadata.tags.find((t) => t !== 'active') || item.metadata.tags[0];
                    return (
                      <tr key={item.path}>
                        <td colSpan={2}>
                          <button
                            type="button"
                            className="glass-row"
                            onClick={() => onOpenNote(item.path)}
                          >
                            <span className="glass-row-name">
                              {item.display_title || item.title}
                            </span>
                            <span className="glass-row-meta">
                              {tag ? `#${tag}` : item.metadata.importance}
                            </span>
                          </button>
                        </td>
                      </tr>
                    );
                  })
                ) : (
                  <tr>
                    <td colSpan={2} className="glass-empty">
                      No projects yet
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </section>

          {/* Bottom-Right: Profile */}
          <section
            className={`lobe-card ${activeLobe === 4 ? 'is-active' : ''}`}
            data-lobe="4"
            onMouseEnter={() => onHoverLobe(4)}
            onMouseLeave={() => onHoverLobe(0)}
          >
            <div className="lobe-card-head">
              <div className="lobe-label-group">
                <span className="lobe-node-dot" />
                <h2 className="lobe-title">Profile</h2>
                <span className="lobe-count">{overviews.length}</span>
              </div>
              <button type="button" className="lobe-all-btn" onClick={onNavigateProfile}>
                <span>Edit</span>
                <ArrowRight size={13} />
              </button>
            </div>
            <div className="lobe-meter" aria-hidden="true">
              <span
                className="lobe-meter-fill"
                style={{ width: `${Math.min(100, Math.max(16, overviews.length * 14))}%` }}
              />
            </div>

            <table className="glass-table" aria-label="Profile and rules">
              <tbody>
                {orderedOverviews.length > 0 ? (
                  orderedOverviews.map((doc) => (
                    <tr key={doc.name}>
                      <td colSpan={2}>
                        <button
                          type="button"
                          className="glass-row"
                          onClick={() => onOpenNote(doc.name)}
                        >
                          <span className="glass-row-name">
                            {OVERVIEW_LABELS[doc.name] || doc.title}
                          </span>
                          <span className="glass-row-meta">open</span>
                        </button>
                      </td>
                    </tr>
                  ))
                ) : (
                  <tr>
                    <td colSpan={2}>
                      <button
                        type="button"
                        className="glass-row"
                        onClick={
                          (status?.available_modes ?? []).includes('shared')
                            ? onSwitchToShared
                            : onNavigateProfile
                        }
                      >
                        <span className="glass-row-name">
                          {(status?.available_modes ?? []).includes('shared')
                            ? 'Switch to Shared'
                            : 'Starter vault'}
                        </span>
                        <span className="glass-row-meta">profile</span>
                      </button>
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </section>
        </div>
      </div>
    </section>
  );
}
