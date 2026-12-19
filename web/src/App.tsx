import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { api } from './api/client';
import { ConnectView } from './components/ConnectView';
import { CortexHero } from './components/CortexHero';
import { useDesktopCapture } from './components/desktopCapture';
import { MemoriesView } from './components/MemoriesView';
import { MemoryModal } from './components/MemoryModal';
import { NoteDrawer } from './components/NoteDrawer';
import { ProfileView } from './components/ProfileView';
import { ProjectsView } from './components/ProjectsView';
import { SearchPalette } from './components/SearchPalette';
import { ToastStack } from './components/Toast';
import { TopBar } from './components/TopBar';
import type {
  AppView,
  ContextPackResponse,
  McpConfigsResponse,
  MemoryKind,
  MemoryNode,
  MemoryNote,
  MemorySummaryItem,
  OverviewItem,
  SaveMemoryPayload,
  ToastItem,
  VaultMode,
  VaultStatus,
} from './types';

export function App() {
  const [status, setStatus] = useState<VaultStatus | null>(null);
  const [allMemories, setAllMemories] = useState<MemorySummaryItem[]>([]);
  const [nodes, setNodes] = useState<MemoryNode[]>([]);
  const [mapTarget, setMapTarget] = useState<string | null>(null);
  const [filteredMemories, setFilteredMemories] = useState<MemorySummaryItem[]>([]);
  const [overviews, setOverviews] = useState<OverviewItem[]>([]);
  const [contextPack, setContextPack] = useState<ContextPackResponse | null>(null);
  const [mcpConfigs, setMcpConfigs] = useState<McpConfigsResponse | null>(null);

  const [activeView, setActiveView] = useState<AppView>(() =>
    window.location.hash === '#projects' ? 'projects' : 'home',
  );
  const [paused, setPaused] = useState(() => localStorage.getItem('aion.motion') === 'paused');
  const [switchingVault, setSwitchingVault] = useState<boolean>(false);
  const [savingAutoMemory, setSavingAutoMemory] = useState(false);
  const workspaceRequest = useRef(0);
  const [copiedPackTop, setCopiedPackTop] = useState<boolean>(false);

  // MemoriesView filters
  const [memQuery, setMemQuery] = useState('');
  const [memType, setMemType] = useState<MemoryKind | ''>('');
  const [memTag, setMemTag] = useState('');
  const [memAssistant, setMemAssistant] = useState('');
  const [memLoading, setMemLoading] = useState(false);

  // Overviews & Connect loading states
  const [overviewsLoading, setOverviewsLoading] = useState(false);
  const [savingOverview, setSavingOverview] = useState(false);
  const [connectLoading, setConnectLoading] = useState(false);

  // NoteDrawer state
  const [drawerOpen, setDrawerOpen] = useState(false);
  const noteRequest = useRef(0);
  const [activeNote, setActiveNote] = useState<MemoryNote | null>(null);
  const [noteLoading, setNoteLoading] = useState(false);
  const [savingNote, setSavingNote] = useState(false);

  // New Memory Modal state
  const [newModalOpen, setNewModalOpen] = useState(false);
  const [newModalDefaultProject, setNewModalDefaultProject] = useState('');

  // Command Palette (Ctrl+K)
  const [paletteOpen, setPaletteOpen] = useState(false);

  // Toasts
  const [toasts, setToasts] = useState<ToastItem[]>([]);

  const dismissToast = useCallback((id: string) => {
    setToasts((prev) => prev.map((t) => (t.id === id ? { ...t, leaving: true } : t)));
    window.setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 240);
  }, []);

  const pushToast = useCallback(
    (message: string, tone: ToastItem['tone'] = 'info') => {
      const id = `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
      setToasts((prev) => [...prev.slice(-3), { id, message, tone }]);
      window.setTimeout(() => dismissToast(id), 3200);
    },
    [dismissToast],
  );

  const loadWorkspaceData = useCallback(async (selected?: VaultStatus) => {
    const request = ++workspaceRequest.current;
    try {
      const [statusRes, memoriesRes] = await Promise.all([
        selected ?? api.getStatus(),
        api.getWorkspaceMemories(),
      ]);
      if (request !== workspaceRequest.current) return false;
      setStatus(statusRes);
      setAllMemories(memoriesRes.items);
      setNodes(memoriesRes.nodes);
      return true;
    } catch (err) {
      if (request !== workspaceRequest.current) return false;
      const msg = err instanceof Error ? err.message : 'Unable to reach Aion API';
      pushToast(msg, 'error');
      return false;
    }
  }, [pushToast]);

  useDesktopCapture(
    status,
    switchingVault || savingAutoMemory || newModalOpen || drawerOpen || paletteOpen ||
      (activeView !== 'home' && activeView !== 'connect'),
    loadWorkspaceData,
    pushToast,
  );

  const loadOverviews = useCallback(async () => {
    setOverviewsLoading(true);
    try {
      const res = await api.getOverviews();
      setOverviews(res.items);
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Failed to load overviews';
      pushToast(msg, 'error');
    } finally {
      setOverviewsLoading(false);
    }
  }, [pushToast]);

  const loadConnectData = useCallback(async () => {
    setConnectLoading(true);
    try {
      const [packRes, mcpRes] = await Promise.all([
        api.getContextPack(),
        api.getMcpConfigs(),
      ]);
      setContextPack(packRes);
      setMcpConfigs(mcpRes);
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Failed to load AI Connect data';
      pushToast(msg, 'error');
    } finally {
      setConnectLoading(false);
    }
  }, [pushToast]);

  useEffect(() => {
    void loadWorkspaceData();
  }, [loadWorkspaceData]);

  // External writers (MCP and Obsidian) do not go through the web save handlers.
  // Check summaries only while a list is visible. Leave drafts and search input alone.
  useEffect(() => {
    if (switchingVault || drawerOpen || newModalOpen || paletteOpen ||
        activeView === 'profile' || activeView === 'connect') return;

    let cancelled = false;
    let pending = false;
    let reported = false;
    const check = async () => {
      if (document.hidden || pending) return;
      const request = workspaceRequest.current;
      pending = true;
      try {
        const latest = await api.getWorkspaceMemories();
        if (cancelled || request !== workspaceRequest.current) return;
        reported = false;
        if (!status || latest.auto_memory !== status.auto_memory ||
            JSON.stringify(latest.items) !== JSON.stringify(allMemories) ||
            JSON.stringify(latest.nodes) !== JSON.stringify(nodes)) {
          await loadWorkspaceData();
        }
      } catch {
        if (!cancelled && !reported && request === workspaceRequest.current) {
          pushToast('Aion is offline. Retrying the memory refresh.', 'error');
          reported = true;
        }
      } finally {
        pending = false;
      }
    };
    const timer = window.setInterval(check, 10000);
    window.addEventListener('focus', check);
    document.addEventListener('visibilitychange', check);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
      window.removeEventListener('focus', check);
      document.removeEventListener('visibilitychange', check);
    };
  }, [activeView, switchingVault, drawerOpen, newModalOpen, paletteOpen,
      allMemories, nodes, status, loadWorkspaceData, pushToast]);

  useEffect(() => {
    if (activeView === 'profile') {
      void loadOverviews();
    } else if (activeView === 'connect') {
      void loadConnectData();
    }
  }, [activeView, loadOverviews, loadConnectData]);

  // Filtered memories query for MemoriesView
  useEffect(() => {
    if (activeView !== 'memories' || switchingVault) return;
    if (!memQuery && !memType && !memTag && !memAssistant) {
      setFilteredMemories(allMemories);
      setMemLoading(false);
      return;
    }
    let cancelled = false;
    setMemLoading(true);
    const timer = window.setTimeout(() => {
      api
        .getMemories({
          q: memQuery,
          type: memType,
          tag: memTag,
          assistant: memAssistant,
          limit: 80,
        })
        .then((res) => {
          if (!cancelled) setFilteredMemories(res.items);
        })
        .catch((err) => {
          if (!cancelled) {
            const msg = err instanceof Error ? err.message : 'Memory search failed';
            pushToast(msg, 'error');
          }
        })
        .finally(() => {
          if (!cancelled) setMemLoading(false);
        });
    }, 80);

    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [activeView, switchingVault, allMemories, memQuery, memType, memTag, memAssistant, pushToast]);

  // Global Ctrl+K / Cmd+K shortcut for instant SearchPalette
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (document.querySelector('dialog[open]')) return;
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setPaletteOpen((prev) => !prev);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  const allTags = useMemo(() => {
    const set = new Set<string>();
    for (const item of allMemories) {
      for (const t of item.metadata.tags) set.add(t);
    }
    return Array.from(set).sort((a, b) => a.localeCompare(b));
  }, [allMemories]);

  const allAssistants = useMemo(() => {
    const set = new Set<string>(status?.assistants ?? []);
    for (const item of allMemories) {
      if (item.assistant) set.add(item.assistant);
    }
    return Array.from(set).sort((a, b) => a.localeCompare(b));
  }, [status, allMemories]);

  // Handlers
  const handleAutoMemory = async () => {
    if (savingAutoMemory || switchingVault || status?.mode !== 'shared') return;
    setSavingAutoMemory(true);
    ++workspaceRequest.current;
    try {
      const next = await api.setAutoMemory(!status.auto_memory);
      ++workspaceRequest.current;
      setStatus(next);
      pushToast(next.auto_memory ? 'Smart Auto-Memory enabled' : 'Smart Auto-Memory paused', 'success');
    } catch (err) {
      pushToast(err instanceof Error ? err.message : 'Could not change Smart Auto-Memory', 'error');
    } finally {
      setSavingAutoMemory(false);
    }
  };

  const handleSwitchVault = async (mode: VaultMode) => {
    if (switchingVault || savingAutoMemory || savingNote || savingOverview) return;
    ++workspaceRequest.current;
    setSwitchingVault(true);
    try {
      // The server switches its active vault. Wait for confirmation before reading any rows.
      const updatedStatus = await api.switchVault(mode);
      ++noteRequest.current;
      setDrawerOpen(false);
      setStatus(updatedStatus);
      setActiveNote(null);
      setAllMemories([]);
      setNodes([]);
      setMapTarget(null);
      setFilteredMemories([]);
      setOverviews([]);
      setContextPack(null);
      setMcpConfigs(null);
      setCopiedPackTop(false);
      setMemQuery('');
      setMemType('');
      setMemTag('');
      setMemAssistant('');
      if (!await loadWorkspaceData(updatedStatus)) return;
      if (activeView === 'connect') await loadConnectData();
      if (activeView === 'profile') await loadOverviews();
      pushToast(
        `Switched to ${mode === 'shared' ? 'Shared AI Memory' : 'Starter Vault'}`,
        'success',
      );
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Could not switch vault mode';
      pushToast(msg, 'error');
    } finally {
      setSwitchingVault(false);
    }
  };

  const handleOpenNote = async (path: string) => {
    if (switchingVault) return;
    const request = ++noteRequest.current;
    setActiveNote(null);
    setDrawerOpen(true);
    setNoteLoading(true);
    try {
      const note = await api.getMemoryNote(path);
      if (request !== noteRequest.current) return;
      setActiveNote(note);
    } catch (err) {
      if (request !== noteRequest.current) return;
      const msg = err instanceof Error ? err.message : 'Unable to open memory note';
      pushToast(msg, 'error');
      setDrawerOpen(false);
    } finally {
      if (request === noteRequest.current) setNoteLoading(false);
    }
  };

  const handleSaveMemoryFromDrawer = async (payload: SaveMemoryPayload) => {
    setSavingNote(true);
    try {
      const updated = await api.saveMemory(payload);
      setActiveNote(updated);
      await loadWorkspaceData();
      pushToast('Memory updated', 'success');
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Failed to save memory';
      pushToast(msg, 'error');
    } finally {
      setSavingNote(false);
    }
  };

  const handleCreateMemory = async (payload: SaveMemoryPayload) => {
    setSavingNote(true);
    try {
      const created = await api.saveMemory(payload);
      setNewModalOpen(false);
      setNewModalDefaultProject('');
      await loadWorkspaceData();
      pushToast(`Saved "${created.display_title || created.title}"`, 'success');
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Failed to create memory';
      pushToast(msg, 'error');
    } finally {
      setSavingNote(false);
    }
  };

  const handleSaveOverview = async (name: string, content: string) => {
    setSavingOverview(true);
    try {
      const updated = await api.updateOverview(name, content);
      setOverviews((prev) =>
        prev.map((item) => (item.name === updated.name ? updated : item)),
      );
      if (activeNote && activeNote.is_overview && activeNote.path.endsWith(name)) {
        setActiveNote({ ...activeNote, content: updated.content, markdown: updated.content });
      }
      pushToast(`Saved ${name}`, 'success');
    } catch (err) {
      const msg = err instanceof Error ? err.message : `Failed to save ${name}`;
      pushToast(msg, 'error');
    } finally {
      setSavingOverview(false);
    }
  };

  const copyToClipboard = async (text: string, label: string) => {
    try {
      await navigator.clipboard.writeText(text);
      pushToast(`${label} copied to clipboard`, 'success');
    } catch {
      pushToast(`Could not copy ${label}`, 'error');
    }
  };

  const handleCopyContextPackTop = async () => {
    try {
      const pack = await api.getContextPack();
      setContextPack(pack);
      await copyToClipboard(pack.markdown, 'Context Pack');
      setCopiedPackTop(true);
      window.setTimeout(() => setCopiedPackTop(false), 1800);
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Could not fetch Context Pack';
      pushToast(msg, 'error');
    }
  };

  const navigateMemoriesWithFilter = (opts: { type?: MemoryKind; tag?: string; assistant?: string }) => {
    setMemQuery('');
    setMemType(opts.type ?? '');
    setMemTag(opts.tag ?? '');
    setMemAssistant(opts.assistant ?? '');
    setActiveView('memories');
  };

  return (
    <div className="app-shell" data-view={activeView} data-motion={paused ? 'paused' : 'live'}>
      <TopBar
        status={status}
        activeView={activeView}
        switchingVault={switchingVault || savingAutoMemory}
        onToggleAutoMemory={handleAutoMemory}
        copiedPack={copiedPackTop}
        paused={paused}
        onToggleMotion={() => {
          localStorage.setItem('aion.motion', paused ? 'live' : 'paused');
          setPaused(!paused);
        }}
        onSelectView={setActiveView}
        onSwitchVault={handleSwitchVault}
        onOpenSearch={() => setPaletteOpen(true)}
        onOpenNewMemory={() => {
          setNewModalDefaultProject('');
          setNewModalOpen(true);
        }}
        onCopyContextPack={handleCopyContextPackTop}
      />

      <main className="app-main">
        {activeView === 'home' && (
          <CortexHero
            target={mapTarget}
            onLocated={() => setMapTarget(null)}
            status={status}
            allMemories={allMemories}
            nodes={nodes}
            paused={paused || drawerOpen || newModalOpen || paletteOpen}
            onOpenNote={handleOpenNote}
            onBrowse={navigateMemoriesWithFilter}
          />
        )}

        {activeView === 'memories' && (
          <MemoriesView
            items={filteredMemories}
            loading={memLoading}
            query={memQuery}
            typeFilter={memType}
            tagFilter={memTag}
            assistantFilter={memAssistant}
            availableTags={allTags}
            availableAssistants={allAssistants}
            onQueryChange={setMemQuery}
            onTypeChange={setMemType}
            onTagChange={setMemTag}
            onAssistantChange={setMemAssistant}
            onOpenNote={handleOpenNote}
          />
        )}

        {activeView === 'profile' && (
          <ProfileView
            mode={status?.mode ?? 'shared'}
            canSwitchToShared={(status?.available_modes ?? []).includes('shared')}
            overviews={overviews}
            loading={overviewsLoading}
            saving={savingOverview}
            onSwitchToShared={() => handleSwitchVault('shared')}
            onSaveOverview={handleSaveOverview}
          />
        )}

        {activeView === 'projects' && (
          <ProjectsView
            memories={allMemories}
            onOpenNote={handleOpenNote}
            onQuickCreate={(projectTag) => {
              setNewModalDefaultProject(projectTag);
              setNewModalOpen(true);
            }}
          />
        )}

        {activeView === 'connect' && (
          <ConnectView
            desktopCapture={!!status?.desktop_capture}
            enabled={!!status?.auto_memory}
            contextPack={contextPack}
            mcpConfigs={mcpConfigs}
            loading={connectLoading}
            onRefresh={loadConnectData}
            onCopyText={copyToClipboard}
          />
        )}
      </main>

      <NoteDrawer
        open={drawerOpen}
        note={activeNote}
        loading={noteLoading}
        saving={savingNote}
        assistants={allAssistants}
        onClose={() => {
          ++noteRequest.current;
          setDrawerOpen(false);
        }}
        onSaveMemory={handleSaveMemoryFromDrawer}
        onSaveOverview={handleSaveOverview}
      />

      <MemoryModal
        open={newModalOpen}
        saving={savingNote}
        defaultProject={newModalDefaultProject}
        assistants={allAssistants}
        onClose={() => setNewModalOpen(false)}
        onSubmit={handleCreateMemory}
      />

      <SearchPalette
        open={paletteOpen}
        nodes={nodes}
        onLocate={(path) => {
          setMapTarget(path);
          setActiveView('home');
        }}
        initialItems={allMemories}
        onClose={() => setPaletteOpen(false)}
        onSelectNote={handleOpenNote}
      />

      <ToastStack toasts={toasts} onDismiss={dismissToast} />
    </div>
  );
}
