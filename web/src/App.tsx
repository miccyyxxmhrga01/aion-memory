import { useCallback, useEffect, useMemo, useState } from 'react';
import { api } from './api/client';
import { ConnectView } from './components/ConnectView';
import { CortexHero } from './components/CortexHero';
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
  LobeId,
  McpConfigsResponse,
  MemoryKind,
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
  const [filteredMemories, setFilteredMemories] = useState<MemorySummaryItem[]>([]);
  const [overviews, setOverviews] = useState<OverviewItem[]>([]);
  const [contextPack, setContextPack] = useState<ContextPackResponse | null>(null);
  const [mcpConfigs, setMcpConfigs] = useState<McpConfigsResponse | null>(null);

  const [activeView, setActiveView] = useState<AppView>('home');
  const [activeLobe, setActiveLobe] = useState<LobeId>(0);
  const [paused, setPaused] = useState<boolean>(false);
  const [switchingVault, setSwitchingVault] = useState<boolean>(false);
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

  const loadWorkspaceData = useCallback(async () => {
    try {
      const [statusRes, memoriesRes, overviewsRes] = await Promise.all([
        api.getStatus(),
        api.getMemories({ limit: 80 }),
        api.getOverviews().catch(() => ({ items: [] as OverviewItem[] })),
      ]);
      setStatus(statusRes);
      setAllMemories(memoriesRes.items);
      setOverviews(overviewsRes.items);
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Unable to reach Aion API';
      pushToast(msg, 'error');
    }
  }, [pushToast]);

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

  useEffect(() => {
    if (activeView === 'profile') {
      void loadOverviews();
    } else if (activeView === 'connect') {
      void loadConnectData();
    }
  }, [activeView, loadOverviews, loadConnectData]);

  // Filtered memories query for MemoriesView
  useEffect(() => {
    if (activeView !== 'memories') return;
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
  }, [activeView, memQuery, memType, memTag, memAssistant, pushToast]);

  // Global Ctrl+K / Cmd+K shortcut for instant SearchPalette
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setPaletteOpen((prev) => !prev);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  // Derived data for Hero & HomeFeed
  const coreRules = useMemo(() => {
    return allMemories
      .filter((m) => m.metadata.type === 'core')
      .sort((a, b) => {
        const aHigh = a.metadata.importance === 'high' ? 0 : 1;
        const bHigh = b.metadata.importance === 'high' ? 0 : 1;
        if (aHigh !== bHigh) return aHigh - bHigh;
        return (b.mtime || 0) - (a.mtime || 0);
      });
  }, [allMemories]);

  const entityNotes = useMemo(() => {
    return allMemories
      .filter((m) => m.metadata.type === 'entity')
      .sort((a, b) => (b.mtime || 0) - (a.mtime || 0));
  }, [allMemories]);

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
  const handleSwitchVault = async (mode: VaultMode) => {
    setSwitchingVault(true);
    try {
      const [updatedStatus, memoriesRes, overviewsRes] = await Promise.all([
        api.switchVault(mode),
        api.getMemories({ limit: 80 }),
        api.getOverviews().catch(() => ({ items: [] as OverviewItem[] })),
      ]);
      setStatus(updatedStatus);
      setAllMemories(memoriesRes.items);
      setOverviews(overviewsRes.items);
      if (activeView === 'connect') await loadConnectData();
      if (activeView === 'memories') {
        const filtered = await api.getMemories({
          q: memQuery,
          type: memType,
          tag: memTag,
          assistant: memAssistant,
          limit: 80,
        });
        setFilteredMemories(filtered.items);
      }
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
    setDrawerOpen(true);
    setNoteLoading(true);
    try {
      const note = await api.getMemoryNote(path);
      setActiveNote(note);
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Unable to open memory note';
      pushToast(msg, 'error');
      setDrawerOpen(false);
    } finally {
      setNoteLoading(false);
    }
  };

  const handleSaveMemoryFromDrawer = async (payload: SaveMemoryPayload) => {
    setSavingNote(true);
    try {
      const updated = await api.saveMemory(payload);
      setActiveNote(updated);
      await loadWorkspaceData();
      if (activeView === 'memories') {
        const res = await api.getMemories({
          q: memQuery,
          type: memType,
          tag: memTag,
          assistant: memAssistant,
          limit: 80,
        });
        setFilteredMemories(res.items);
      }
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
      if (activeView === 'memories') {
        const res = await api.getMemories({
          q: memQuery,
          type: memType,
          tag: memTag,
          assistant: memAssistant,
          limit: 80,
        });
        setFilteredMemories(res.items);
      }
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
      const pack = contextPack ?? (await api.getContextPack());
      setContextPack(pack);
      await copyToClipboard(pack.markdown, 'Context Pack');
      setCopiedPackTop(true);
      window.setTimeout(() => setCopiedPackTop(false), 1800);
    } catch (err) {
      const msg = err instanceof Error ? err.message : 'Could not fetch Context Pack';
      pushToast(msg, 'error');
    }
  };

  const navigateMemoriesWithFilter = (opts: { type?: MemoryKind | ''; tag?: string }) => {
    setMemQuery('');
    setMemType(opts.type ?? '');
    setMemTag(opts.tag ?? '');
    setMemAssistant('');
    setActiveView('memories');
  };

  return (
    <div className="app-shell" data-view={activeView} data-motion={paused ? 'paused' : 'live'}>
      <TopBar
        status={status}
        activeView={activeView}
        paused={paused}
        switchingVault={switchingVault}
        copiedPack={copiedPackTop}
        onSelectView={setActiveView}
        onSwitchVault={handleSwitchVault}
        onOpenSearch={() => setPaletteOpen(true)}
        onOpenNewMemory={() => {
          setNewModalDefaultProject('');
          setNewModalOpen(true);
        }}
        onCopyContextPack={handleCopyContextPackTop}
        onToggleMotion={() => setPaused((p) => !p)}
      />

      <main className="app-main">
        {activeView === 'home' && (
          <CortexHero
            status={status}
            allMemories={allMemories}
            coreRules={coreRules}
            entityNotes={entityNotes}
            overviews={overviews}
            activeLobe={activeLobe}
            paused={paused}
            onHoverLobe={setActiveLobe}
            onOpenNote={handleOpenNote}
            onSwitchToShared={() => handleSwitchVault('shared')}
            onNavigateCore={() => navigateMemoriesWithFilter({ type: 'core' })}
            onNavigateRecent={() => navigateMemoriesWithFilter({})}
            onNavigateProjects={() => setActiveView('projects')}
            onNavigateProfile={() => setActiveView('profile')}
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
        onClose={() => setDrawerOpen(false)}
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
        initialItems={allMemories}
        onClose={() => setPaletteOpen(false)}
        onSelectNote={handleOpenNote}
      />

      <ToastStack toasts={toasts} onDismiss={dismissToast} />
    </div>
  );
}
