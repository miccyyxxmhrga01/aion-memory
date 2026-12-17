import { ChevronRight, Cpu, Layers, ShieldCheck } from 'lucide-react';
import type { MemorySummaryItem } from '../types';
import { formatRelativeTime, formatSnippet } from '../utils/markdown';

interface HomeFeedProps {
  recentMemories: MemorySummaryItem[];
  coreRules: MemorySummaryItem[];
  entityTags: Array<{ tag: string; count: number }>;
  onOpenNote: (path: string) => void;
  onFilterByTag: (tag: string) => void;
  onViewAllMemories: () => void;
}

export function HomeFeed({
  recentMemories,
  coreRules,
  entityTags,
  onOpenNote,
  onFilterByTag,
  onViewAllMemories,
}: HomeFeedProps) {
  return (
    <section className="feed-grid" aria-label="Memory Stream">
      {/* Recent Memories */}
      <div className="panel">
        <div className="panel-header">
          <div className="panel-title-wrap">
            <Cpu size={16} color="#67eef5" />
            <h2 className="panel-title">Recent Memories</h2>
          </div>
          <button type="button" className="btn btn-ghost" onClick={onViewAllMemories}>
            <span>Browse all</span>
            <ChevronRight size={14} />
          </button>
        </div>
        <div className="panel-body">
          {recentMemories.length === 0 ? (
            <div className="empty-state">No memories recorded in this vault yet.</div>
          ) : (
            recentMemories.slice(0, 8).map((item) => (
              <button
                key={item.path}
                type="button"
                className="memory-row"
                onClick={() => onOpenNote(item.path)}
              >
                <div className="memory-row-main">
                  <div className="memory-row-top">
                    <span className="memory-row-title">
                      {item.display_title || item.title}
                    </span>
                    <span className={`kind-pill ${item.metadata.type}`}>
                      {item.metadata.type}
                    </span>
                    {item.assistant && (
                      <span className="assistant-pill">{item.assistant}</span>
                    )}
                    {item.metadata.importance === 'high' && (
                      <span className="importance-pill high">high</span>
                    )}
                  </div>
                  <div className="memory-row-snippet">
                    {formatSnippet(item.snippet, item.display_title || item.title) || item.path}
                  </div>
                </div>
                <div className="memory-row-side">
                  <span className="row-time">
                    {formatRelativeTime(item.metadata.updated || item.mtime)}
                  </span>
                  <ChevronRight size={15} className="row-chevron" />
                </div>
              </button>
            ))
          )}
        </div>
      </div>

      {/* Right Column Stack: Priority Core Rules & Active Entities by Tag */}
      <div className="feed-col-stack">
        <div className="panel">
          <div className="panel-header">
            <div className="panel-title-wrap">
              <ShieldCheck size={16} color="#ffb36b" />
              <h2 className="panel-title">Priority Core Rules</h2>
            </div>
            <span className="panel-meta">{coreRules.length} pinned</span>
          </div>
          <div className="panel-body">
            {coreRules.length === 0 ? (
              <div className="empty-state">No high-priority core rules found.</div>
            ) : (
              coreRules.slice(0, 5).map((rule) => (
                <button
                  key={rule.path}
                  type="button"
                  className="memory-row"
                  onClick={() => onOpenNote(rule.path)}
                >
                  <div className="memory-row-main">
                    <div className="memory-row-top">
                      <span className="memory-row-title">
                        {rule.display_title || rule.title}
                      </span>
                      {rule.assistant && (
                        <span className="assistant-pill">{rule.assistant}</span>
                      )}
                    </div>
                    <div className="memory-row-snippet">
                      {formatSnippet(rule.snippet, rule.display_title || rule.title) || rule.path}
                    </div>
                  </div>
                  <ChevronRight size={15} className="row-chevron" />
                </button>
              ))
            )}
          </div>
        </div>

        <div className="panel">
          <div className="panel-header">
            <div className="panel-title-wrap">
              <Layers size={16} color="#c792ff" />
              <h2 className="panel-title">Active Entities by Tag</h2>
            </div>
            <span className="panel-meta">{entityTags.length} tags</span>
          </div>
          <div className="panel-body">
            {entityTags.length === 0 ? (
              <div className="empty-state">No active entity tags yet.</div>
            ) : (
              <div className="tag-grid">
                {entityTags.slice(0, 18).map(({ tag, count }) => (
                  <button
                    key={tag}
                    type="button"
                    className="tag-chip"
                    onClick={() => onFilterByTag(tag)}
                  >
                    <span>#{tag}</span>
                    <span style={{ opacity: 0.65 }}>{count}</span>
                  </button>
                ))}
              </div>
            )}
          </div>
        </div>
      </div>
    </section>
  );
}
