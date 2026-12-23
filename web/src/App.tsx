import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { api } from './api/client';
import { ConnectView } from './components/ConnectView';
import { CortexHero } from './components/CortexHero';
import { DesktopNotice, HistoryDialog } from './components/HistoryDialog';
import { ImportDialog } from './components/ImportDialog';
import { useDesktopCapture } from './components/desktopCapture';
import { MemoriesView } from './components/MemoriesView';
import { MemoryModal } from './components/MemoryModal';
import { NoteDrawer } from './components/NoteDrawer';
import { ProfileView } from './components/ProfileView';
import { ProjectsView } from './components/ProjectsView';
import { SearchPalette } from './components/SearchPalette';
import { ToastStack } from './components/Toast';
import { TopBar } from './components/TopBar';
import { ExploreView } from './components/ExploreView';
import { OrganizeView } from './components/OrganizeView';
import { SourcesView } from './components/SourcesView';
import { LiveCapture } from './components/Connections';
import { post, type Original } from './components/exploration';
import type { BrainPalette } from './components/cortexGlow';
import { X } from 'lucide-react';
import './styles/explore.css';
import './styles/home.css';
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
  const [highlights,setHighlights]=useState<string[]>([]);
  const [palette,setPalette]=useState<BrainPalette>(()=>{
    const saved = localStorage.getItem('aion.brain');
    return saved==='rose'||saved==='ocean'||saved==='amber' ? saved : 'spectrum';
  });
  const [theme,setTheme]=useState(()=>localStorage.getItem('aion.theme')||'night');
  const [askRequest,setAskRequest]=useState(0);
  const [source,setSource]=useState<{id:string;turn?:string;line?:number}>();
  const [sourceNodes,setSourceNodes]=useState<MemoryNode[]>([]);
  const [line,setLine]=useState<number>();
  const mapNodes=useMemo(()=>[...nodes,...sourceNodes],[nodes,sourceNodes]);
  const [originalsRevision,setOriginalsRevision]=useState(0);
  const refreshOriginals=useCallback(()=>setOriginalsRevision(v=>v+1),[]);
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
  useEffect(()=>{
    if(!status || switchingVault || activeView!=='home')return;
    const controller=new AbortController();
    const fetchOriginals=()=>post<Original[]>('explore/originals',{},controller.signal).then(data=>{
      if(!controller.signal.aborted)setSourceNodes(data.map(v=>({path:'source:'+v.id,title:v.title,links:[]})));
    }).catch(()=>{if(!controller.signal.aborted)setSourceNodes([]);});
    void fetchOriginals();
    const interval=setInterval(()=>{if(!document.hidden)void fetchOriginals();},15000);
    return ()=>{clearInterval(interval);controller.abort();};
  },[status?.vault_path,activeView,switchingVault,originalsRevision]);

  useEffect(()=>{
    const route=()=>{
      const m=window.location.hash.match(/^#sources\/([a-f0-9]+)(?:\/([a-f0-9]+)(?:\/(\d+))?)?$/);
      if(m){setDrawerOpen(false);setSource({id:m[1],turn:m[2],line:m[3]?Number(m[3]):undefined});setActiveView('sources');}
    };
    route();window.addEventListener('hashchange',route);
    return ()=>window.removeEventListener('hashchange',route);
  },[]);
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
  const [tool, setTool] = useState<{ kind: 'history'; path?: string } | { kind: 'import' } | null>(null);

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
    switchingVault || savingAutoMemory || newModalOpen || drawerOpen || paletteOpen || !!tool ||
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
    if (switchingVault || drawerOpen || newModalOpen || paletteOpen || tool ||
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
  }, [activeView, switchingVault, drawerOpen, newModalOpen, paletteOpen, tool,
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
  const handleAutoMemory = async (enableForImport = false) => {
    if (savingAutoMemory || switchingVault || status?.mode !== 'shared') return;
    setSavingAutoMemory(true);
    ++workspaceRequest.current;
    try {
      const next = await api.setAutoMemory(enableForImport || !status.auto_memory);
      ++workspaceRequest.current;
      setStatus(next);
      pushToast(next.auto_memory ? 'Smart Auto-Memory enabled' : 'Smart Auto-Memory paused', 'success');
    } catch (err) {
      if (enableForImport) throw err;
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
      setTool(null);
      ++noteRequest.current;
      setDrawerOpen(false);
      setStatus(updatedStatus);
      setActiveNote(null);
      setAllMemories([]);
      setNodes([]);
      setSourceNodes([]);
      setHighlights([]);
      setSource(undefined);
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

  const handleOpenNote = async (path: string, lineNumber?:number, turn?:string) => {
    if (switchingVault) return;
    if(path.startsWith('source:')){
      setDrawerOpen(false);
      setSource({id:path.slice(7),turn,line:lineNumber});
      setActiveView('sources');
      return;
    }
    setLine(lineNumber);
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

  const setHistoryEnabled = useCallback((enabled: boolean) => {
    ++workspaceRequest.current;
    setStatus(prev => prev && { ...prev, history_enabled: enabled });
  }, []);

  const showChangedNote = (path: string, message: string) => {
    setTool(null);
    setContextPack(null);
    setCopiedPackTop(false);
    void loadWorkspaceData();
    void handleOpenNote(path);
    pushToast(message, 'success');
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
    <div className="app-shell" data-view={activeView} data-theme={theme} data-motion={paused ? 'paused' : 'live'}>
      <TopBar
        onImport={()=>setTool({kind:'import'})}
        onHistory={()=>setTool({kind:'history'})}
        theme={theme} onTheme={t=>{localStorage.setItem('aion.theme',t);setTheme(t);}}
        palette={palette} onPalette={p=>{localStorage.setItem('aion.brain',p);setPalette(p);}}
        status={status}
        activeView={activeView}
        switchingVault={switchingVault || savingAutoMemory}
        onToggleAutoMemory={() => handleAutoMemory()}
        copiedPack={copiedPackTop}
        paused={paused}
        onToggleMotion={() => {
          localStorage.setItem('aion.motion', paused ? 'live' : 'paused');
          setPaused(!paused);
        }}
        onSelectView={v=>{
          if(v==='sources')setSource(undefined);
          if(v==='explore' && activeView==='home')setAskRequest(n=>n+1);
          setActiveView(v);
        }}
        onSwitchVault={handleSwitchVault}
        onOpenSearch={() => setPaletteOpen(true)}
        onOpenNewMemory={() => {
          setNewModalDefaultProject('');
          setNewModalOpen(true);
        }}
        onCopyContextPack={handleCopyContextPackTop}
      />

      <main className="app-main">
        {status && !switchingVault && <>
          <ExploreView key={'explore'+status.vault_path} active={activeView==='explore'} askRequest={askRequest}
            onOpen={handleOpenNote} onMap={paths=>{setHighlights(paths);setMapTarget(null);setActiveView('home');}}
            navigate={setActiveView}/>
          {activeView==='organize' && <OrganizeView key={'organize'+status.vault_path} onChange={()=>void loadWorkspaceData()} onOpenNote={handleOpenNote}/>}
          <SourcesView key={'source'+status.vault_path} initialId={source?.id} initialTurn={source?.turn} initialLine={source?.line}
            onChange={refreshOriginals} active={activeView==='sources'} capture={<LiveCapture onChange={refreshOriginals}/>}/>
        </>}
        {activeView==='home' && !!highlights.length && <div className="lens-home">
            <button onClick={()=>setActiveView('explore')}>Return to results ({highlights.length})</button>
            <button onClick={()=>setHighlights([])} aria-label="Clear highlights"><X size={15}/></button>
        </div>}
        {activeView === 'home' && (
          <CortexHero
            target={mapTarget}
            onLocated={() => setMapTarget(null)}
            status={status}
            allMemories={allMemories}
            nodes={mapNodes}
            highlights={highlights}
            palette={palette}
            paused={paused || drawerOpen || newModalOpen || paletteOpen || !!tool}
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
        line={line} onOpen={handleOpenNote}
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
        onHistory={path => setTool({ kind: 'history', path })}
        onSaveOverview={handleSaveOverview}
      />

      {tool && status && (
        !status.desktop || (tool.kind === 'import' && status.mode !== 'shared') ? (
          <DesktopNotice importing={tool.kind === 'import'} desktop={status.desktop}
            onClose={() => setTool(null)}
            onSwitch={status.desktop && status.available_modes.includes('shared') ? () => {
              setTool(null);
              void handleSwitchVault('shared');
            } : undefined} />
        ) : tool.kind === 'import' ? (
          <ImportDialog enabled={status.auto_memory} busy={savingAutoMemory}
            onEnable={() => handleAutoMemory(true)} onClose={() => setTool(null)}
            onSaved={path => showChangedNote(path, 'Fact imported')} />
        ) : (
          <HistoryDialog nodes={nodes} path={tool.path} enabled={!!status.history_enabled}
            onEnabled={setHistoryEnabled} onClose={() => setTool(null)}
            onRestored={path => showChangedNote(path, 'Version restored')} />
        )
      )}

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
          setHighlights([]);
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
