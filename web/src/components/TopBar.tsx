import { Check, Copy, Pause, Play, Plus, Search } from 'lucide-react';
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { AppView, VaultMode, VaultStatus } from '../types';

interface TopBarProps {
  status: VaultStatus | null;
  activeView: AppView;
  paused: boolean;
  switchingVault: boolean;
  copiedPack: boolean;
  onSelectView: (view: AppView) => void;
  onSwitchVault: (mode: VaultMode) => void;
  onOpenSearch: () => void;
  onOpenNewMemory: () => void;
  onCopyContextPack: () => void;
  onToggleMotion: () => void;
}

const NAV_ITEMS: Array<{ id: AppView; label: string }> = [
  { id: 'home', label: 'Home' },
  { id: 'memories', label: 'Memories' },
  { id: 'profile', label: 'Profile' },
  { id: 'projects', label: 'Projects' },
  { id: 'connect', label: 'Connect' },
];

export function TopBar({
  status,
  activeView,
  paused,
  switchingVault,
  copiedPack,
  onSelectView,
  onSwitchVault,
  onOpenSearch,
  onOpenNewMemory,
  onCopyContextPack,
  onToggleMotion,
}: TopBarProps) {
  const navRef = useRef<HTMLDivElement | null>(null);
  const tabRefs = useRef<Record<string, HTMLButtonElement | null>>({});
  const [pillStyle, setPillStyle] = useState<{ x: number; w: number; ready: boolean }>({
    x: 0,
    w: 0,
    ready: false,
  });

  const measurePill = useCallback(() => {
    const activeEl = tabRefs.current[activeView];
    if (!activeEl) return;
    setPillStyle({
      x: activeEl.offsetLeft,
      w: activeEl.offsetWidth,
      ready: true,
    });
  }, [activeView]);

  useLayoutEffect(() => {
    measurePill();
  }, [measurePill]);

  useEffect(() => {
    window.addEventListener('resize', measurePill);
    return () => window.removeEventListener('resize', measurePill);
  }, [measurePill]);

  const availableModes = status?.available_modes ?? ['shared', 'standalone'];
  const currentMode = status?.mode ?? 'shared';

  return (
    <header className="topbar-wrap">
      <div className="topbar">
        <div className="topbar-brand-group">
          <button
            type="button"
            className="brand-btn"
            onClick={() => onSelectView('home')}
            title="Aion Neural Cortex Hub"
          >
            <svg width="30" height="30" viewBox="0 0 36 36" fill="none" aria-hidden="true">
              <circle cx="18" cy="18" r="15.5" stroke="#67eef5" strokeOpacity="0.45" strokeWidth="1.25" />
              <path
                d="M18 5.5L28.8 11.75V24.25L18 30.5L7.2 24.25V11.75L18 5.5Z"
                stroke="#6ba8ff"
                strokeOpacity="0.6"
                strokeWidth="1.15"
              />
              <circle cx="18" cy="18" r="6.5" stroke="#c792ff" strokeWidth="1.4" />
              <circle cx="18" cy="18" r="2.6" fill="#67eef5" />
            </svg>
            <span className="brand-wordmark">
              <span className="brand-title">Aion</span>
            </span>
          </button>

          <div className="vault-switch" role="group" aria-label="Vault mode">
            {availableModes.map((mode) => {
              const label = mode === 'shared' ? 'Shared' : 'Starter';
              const fullTitle = mode === 'shared' ? 'Shared AI Memory' : 'Starter Vault';
              const active = currentMode === mode;
              return (
                <button
                  key={mode}
                  type="button"
                  disabled={switchingVault}
                  title={fullTitle}
                  className={`vault-switch-btn ${active ? 'active' : ''}`}
                  onClick={() => {
                    if (!active) onSwitchVault(mode);
                  }}
                >
                  <span className="vault-dot" />
                  <span>{label}</span>
                </button>
              );
            })}
          </div>
        </div>

        <nav ref={navRef} className="nav-tabs" aria-label="Primary navigation">
          <span
            className="nav-pill"
            style={{
              width: `${pillStyle.w}px`,
              transform: `translateX(${pillStyle.x}px)`,
              opacity: pillStyle.ready ? 1 : 0,
            }}
            aria-hidden="true"
          />
          {NAV_ITEMS.map((item) => {
            const isActive = activeView === item.id;
            return (
              <button
                key={item.id}
                ref={(el) => {
                  tabRefs.current[item.id] = el;
                }}
                type="button"
                className={`nav-tab ${isActive ? 'active' : ''}`}
                onClick={() => onSelectView(item.id)}
              >
                {item.label}
              </button>
            );
          })}
        </nav>

        <div className="topbar-actions">
          <button
            type="button"
            className="btn"
            onClick={onOpenSearch}
            title="Search memories (Ctrl+K)"
          >
            <Search size={14} />
            <span className="topbar-action-label">Search</span>
            <span className="kbd-chip">Ctrl+K</span>
          </button>

          <button
            type="button"
            className="btn"
            onClick={onCopyContextPack}
            title="Copy context for ChatGPT / Gemini / Claude"
          >
            {copiedPack ? <Check size={14} color="#67eef5" /> : <Copy size={14} />}
            <span className="topbar-action-label">{copiedPack ? 'Copied' : 'Copy'}</span>
          </button>

          <button type="button" className="btn btn-primary" onClick={onOpenNewMemory}>
            <Plus size={15} />
            <span>New</span>
          </button>

          <button
            type="button"
            className="btn btn-icon"
            onClick={onToggleMotion}
            aria-label={paused ? 'Resume 3D motion' : 'Pause 3D motion'}
            title={paused ? 'Resume Motion' : 'Pause Motion'}
          >
            {paused ? <Play size={14} /> : <Pause size={14} />}
          </button>
        </div>
      </div>
    </header>
  );
}
