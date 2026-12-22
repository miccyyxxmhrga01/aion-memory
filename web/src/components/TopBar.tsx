import { useRef } from 'react';
import {
  Archive,
  BookOpen,
  Check,
  Copy,
  FileUp,
  Folder,
  History,
  LayoutGrid,
  Link2,
  Network,
  Plus,
  Search,
  Settings,
  User,
  X,
} from 'lucide-react';
import type { AppView, VaultMode, VaultStatus } from '../types';
import type { BrainPalette } from './cortexGlow';

interface TopBarProps {
  status: VaultStatus | null;
  activeView: AppView;
  switchingVault: boolean;
  copiedPack: boolean;
  paused: boolean;
  palette: BrainPalette;
  onPalette: (v: BrainPalette) => void;
  theme: string;
  onTheme: (v: string) => void;
  onToggleMotion: () => void;
  onToggleAutoMemory: () => void;
  onSelectView: (view: AppView) => void;
  onSwitchVault: (mode: VaultMode) => void;
  onOpenSearch: () => void;
  onOpenNewMemory: () => void;
  onImport: () => void;
  onHistory: () => void;
  onCopyContextPack: () => void;
}

const logo = new URL('../assets/aion.svg', import.meta.url).href;

const NAV_ITEMS: Array<{ id: AppView; label: string }> = [
  { id: 'home', label: 'Home' },
  { id: 'explore', label: 'Ask Aion' },
  { id: 'memories', label: 'Memories' },
  { id: 'organize', label: 'Organize' },
  { id: 'sources', label: 'Sources' },
  { id: 'projects', label: 'Projects' },
  { id: 'profile', label: 'Profile' },
  { id: 'connect', label: 'Connect' },
];

export function TopBar({
  status,
  activeView,
  switchingVault,
  copiedPack,
  paused,
  onToggleMotion,
  onSelectView,
  onSwitchVault,
  onOpenSearch,
  onOpenNewMemory,
  onCopyContextPack,
  onToggleAutoMemory,
  theme,
  palette,
  onTheme,
  onPalette,
  onImport,
  onHistory,
}: TopBarProps) {
  const settings = useRef<HTMLDialogElement>(null);
  const tools = useRef<HTMLDialogElement>(null);
  const availableModes = status?.available_modes ?? ['shared', 'standalone'];
  const currentMode = status?.mode ?? 'shared';

  const home = activeView === 'home';
  const commands = [
    { label: 'Memories', icon: BookOpen, action: () => onSelectView('memories') },
    { label: 'Organize', icon: Network, action: () => onSelectView('organize') },
    { label: 'Sources', icon: Archive, action: () => onSelectView('sources') },
    { label: 'Projects', icon: Folder, action: () => onSelectView('projects') },
    { label: 'Profile', icon: User, action: () => onSelectView('profile') },
    { label: 'Connect', icon: Link2, action: () => onSelectView('connect') },
    { label: 'Import', icon: FileUp, action: onImport },
    { label: 'Version history', icon: History, action: onHistory },
    { label: 'Search memories', icon: Search, action: onOpenSearch },
    { label: 'Settings', icon: Settings, action: () => settings.current?.showModal() },
  ];
  return (
    <div className={home ? 'home-tools' : 'topbar-wrap'}>
      {home ? (
        <>
          <div className="home-brand">
            <img src={logo} alt="" width="34" height="34" />
            Aion
          </div>
          <nav className="home-actions" aria-label="Dashboard controls">
            <button className="home-ask" onClick={() => onSelectView('explore')}>
              <Search size={17} />
              Ask Aion
            </button>
            <button aria-label="New memory" title="New memory" onClick={onOpenNewMemory}>
              <Plus size={20} />
            </button>
            <button
              aria-label="Open tools"
              title="Tools"
              aria-haspopup="dialog"
              onClick={() => tools.current?.showModal()}
            >
              <LayoutGrid size={18} />
            </button>
          </nav>
          <dialog
            ref={tools}
            className="dashboard-dialog home-menu"
            aria-labelledby="tools-title"
            onClick={(e) => {
              if (e.target === e.currentTarget) tools.current?.close();
            }}
          >
            <section>
              <div className="dialog-top">
                <h2 id="tools-title">Tools</h2>
                <button className="bar-icon" aria-label="Close tools" onClick={() => tools.current?.close()}>
                  <X size={19} />
                </button>
              </div>
              <nav>
                {commands.map(({ label, icon: Icon, action }) => (
                  <button
                    key={label}
                    disabled={switchingVault}
                    onClick={() => {
                      tools.current?.close();
                      action();
                    }}
                  >
                    <Icon size={17} />
                    {label}
                  </button>
                ))}
              </nav>
            </section>
          </dialog>
        </>
      ) : (
        <header className="topbar">
          <div className="topbar-brand-group">
            <button
              type="button"
              className="brand-btn"
              onClick={() => onSelectView('home')}
              title="Aion home"
            >
              <img className="brand-symbol" src={logo} alt="" width="36" height="36" />
              <span className="brand-title">Aion</span>
            </button>

            <span className="vault-name" title={status?.vault_path}>
              {status ? (currentMode === 'shared' ? 'Shared' : 'Starter') : 'Connecting'}
            </span>
          </div>

          <nav className="nav-tabs" aria-label="Primary navigation">
            {NAV_ITEMS.map((item) => (
              <button
                key={item.id}
                type="button"
                className="nav-tab"
                aria-current={activeView === item.id ? 'page' : undefined}
                onClick={() => onSelectView(item.id)}
              >
                {item.label}
              </button>
            ))}
          </nav>

          <div className="topbar-actions">
            <button
              type="button"
              className="bar-icon"
              onClick={onOpenSearch}
              title="Search memories (Ctrl+K)"
              aria-label="Search memories"
            >
              <Search size={18} />
            </button>
            <button
              type="button"
              className="bar-icon"
              onClick={onCopyContextPack}
              title={copiedPack ? 'Copied' : 'Copy context for ChatGPT, Gemini or Claude'}
              aria-label="Copy context"
            >
              {copiedPack ? <Check size={18} color="var(--cyan)" /> : <Copy size={17} />}
            </button>
            <button
              type="button"
              className="bar-icon"
              onClick={() => settings.current?.showModal()}
              title="Settings"
              aria-label="Settings"
              aria-haspopup="dialog"
            >
              <Settings size={18} />
            </button>
            <button type="button" className="bar-new" onClick={onOpenNewMemory} aria-label="New memory">
              <Plus size={16} strokeWidth={2.2} aria-hidden="true" />
              <span>
                New<span className="wide-label"> memory</span>
              </span>
            </button>
          </div>
        </header>
      )}
      <dialog
        ref={settings}
        className="dashboard-dialog"
        aria-labelledby="settings-title"
        onClick={(event) => {
          if (event.target === event.currentTarget) settings.current?.close();
        }}
      >
        <section>
          <div className="dialog-top">
            <h2 id="settings-title">Settings</h2>
            <button
              className="bar-icon"
              aria-label="Close settings"
              onClick={() => settings.current?.close()}
            >
              <X size={18} />
            </button>
          </div>
          <div className="settings-row">
            <span>Memory vault</span>
            <div className="vault-switch" role="group" aria-label="Memory vault">
              {availableModes.map((mode) => (
                <button
                  key={mode}
                  type="button"
                  disabled={!status || switchingVault}
                  aria-pressed={currentMode === mode}
                  onClick={() => {
                    if (mode !== currentMode) onSwitchVault(mode);
                  }}
                >
                  {mode === 'shared' ? 'Shared' : 'Starter'}
                </button>
              ))}
            </div>
          </div>
          <p className="vault-path">{status?.vault_path}</p>
          <p>Switching vaults changes the notes shown in all Aion tabs on this server.</p>
          <label className="settings-row lens-preference">
            Interface theme
            <select value={theme} onChange={(e) => onTheme(e.target.value)}>
              <option value="night">Midnight</option>
              <option value="plum">Plum</option>
              <option value="spruce">Spruce</option>
            </select>
          </label>
          <label className="settings-row lens-preference">
            Brain palette
            <select value={palette} onChange={(e) => onPalette(e.target.value as BrainPalette)}>
              <option value="spectrum">Spectrum</option>
              <option value="rose">Rose</option>
              <option value="ocean">Ocean</option>
              <option value="amber">Amber</option>
            </select>
          </label>
          {status?.mode === 'shared' && typeof status.auto_memory === 'boolean' && (
            <>
              <div className="settings-row">
                <span>Smart Auto-Memory</span>
                <button
                  type="button"
                  role="switch"
                  className="motion-switch"
                  aria-label="Smart Auto-Memory"
                  aria-describedby="auto-memory-help"
                  aria-checked={status.auto_memory}
                  disabled={switchingVault}
                  onClick={onToggleAutoMemory}
                />
              </div>
              <p id="auto-memory-help">
                {status.auto_memory
                  ? 'Connected assistants can save confirmed preferences, decisions and milestones. Find them under #auto-memory.'
                  : 'Automatic saves are paused. You can still add memories manually.'}
              </p>
            </>
          )}
          <div className="settings-row">
            <span>Floating motion</span>
            <button
              type="button"
              role="switch"
              aria-checked={!paused}
              className="motion-switch"
              aria-label="Brain and galaxy motion"
              onClick={onToggleMotion}
            />
          </div>
          <p className="motion-help">Drag a dot to pull the network. Drag the background to rotate.</p>
          <p className="reduced-help">Your device’s reduced motion setting keeps the network still.</p>
        </section>
      </dialog>
    </div>
  );
}
