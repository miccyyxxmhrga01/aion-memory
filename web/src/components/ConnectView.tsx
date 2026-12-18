import { Check, Copy, Monitor, RefreshCw, Sparkles, Terminal } from 'lucide-react';
import { useMemo, useState } from 'react';
import type { ContextPackResponse, McpConfigsResponse } from '../types';
import { formatRelativeTime } from '../utils/markdown';
import { desktopInstructions, isDesktopSource } from './desktopCapture';

interface ConnectViewProps {
  desktopCapture: boolean;
  enabled: boolean;
  contextPack: ContextPackResponse | null;
  mcpConfigs: McpConfigsResponse | null;
  loading: boolean;
  onRefresh: () => void;
  onCopyText: (text: string, label: string) => Promise<void>;
}

const CLIENT_TABS = ['Claude', 'Codex', 'Antigravity', 'ChatGPT', 'Gemini'] as const;

export function ConnectView({
  desktopCapture,
  enabled,
  contextPack,
  mcpConfigs,
  loading,
  onRefresh,
  onCopyText,
}: ConnectViewProps) {
  const [activeClient, setActiveClient] = useState<string>(desktopCapture ? 'Gemini' : 'Claude');
  const [section, setSection] = useState<'pack' | 'config'>(desktopCapture ? 'config' : 'pack');
  const [copiedPack, setCopiedPack] = useState(false);
  const [copiedMcp, setCopiedMcp] = useState(false);

  const clientEntries = useMemo(() => {
    const configs = mcpConfigs?.configs ?? {};
    const keys = Object.keys(configs);
    const ordered: string[] = [];

    for (const tab of CLIENT_TABS) {
      const match = keys.find((k) => k.toLowerCase() === tab.toLowerCase());
      if (match) ordered.push(match);
    }
    for (const k of keys) {
      if (!ordered.includes(k)) ordered.push(k);
    }
    return ordered.length > 0 ? ordered : [...CLIENT_TABS];
  }, [mcpConfigs]);

  const currentTab = clientEntries.includes(activeClient) ? activeClient : clientEntries[0];
  const instructions = desktopCapture && isDesktopSource(currentTab) ? desktopInstructions(currentTab) : '';
  const currentConfig = mcpConfigs?.configs?.[currentTab] ?? null;
  const formattedConfig =
    currentConfig === null
      ? '// No config returned for this client yet.'
      : typeof currentConfig === 'string'
        ? currentConfig
        : JSON.stringify(currentConfig, null, 2);

  const sectionList = useMemo(() => {
    const raw = contextPack?.sections;
    if (!raw) return [];
    if (Array.isArray(raw)) {
      return raw.map((item) =>
        typeof item === 'string' ? item : item.title || item.name || 'Section',
      );
    }
    if (typeof raw === 'object') {
      return Object.keys(raw);
    }
    return [];
  }, [contextPack]);

  const handleCopyPack = async () => {
    if (!contextPack?.markdown) return;
    await onCopyText(contextPack.markdown, 'Context Pack');
    setCopiedPack(true);
    window.setTimeout(() => setCopiedPack(false), 1800);
  };

  const handleCopyMcp = async () => {
    if (instructions) await onCopyText(instructions, currentTab + ' instructions');
    else await onCopyText(formattedConfig, `${currentTab} MCP config`);
    setCopiedMcp(true);
    window.setTimeout(() => setCopiedMcp(false), 1800);
  };

  return (
    <section aria-label="AI Connect and MCP Configs">
      <div className="view-header">
        <div>
          <h1 className="view-title">AI Connect</h1>
          <p className="view-subtitle">
            {desktopCapture ? 'Connect your assistants to the shared vault.' : 'Copy context for a chat or configure a local MCP client.'}
          </p>
        </div>
        <button type="button" className="btn" onClick={onRefresh} disabled={loading}>
          <RefreshCw size={14} />
          <span>{loading ? 'Refreshing...' : 'Refresh'}</span>
        </button>
      </div>

      <div className="connect-switch filter-pill-group" role="group" aria-label="Connection options">
        <button type="button" aria-pressed={section === 'pack'} className={`filter-pill ${section === 'pack' ? 'active' : ''}`}
          onClick={() => setSection('pack')}>Context pack</button>
        <button type="button" aria-pressed={section === 'config'} className={`filter-pill ${section === 'config' ? 'active' : ''}`}
          onClick={() => setSection('config')}>Assistants</button>
      </div>
      <div className="connect-grid" data-section={section}>
        {/* Context Pack Panel */}
        <div className="panel pack-panel">
          <div className="panel-header">
            <div className="panel-title-wrap">
              <Sparkles size={16} color="#67eef5" />
              <h2 className="panel-title">Context pack</h2>
            </div>
            <button
              type="button"
              className="btn btn-primary"
              disabled={!contextPack?.markdown}
              onClick={handleCopyPack}
            >
              {copiedPack ? <Check size={14} /> : <Copy size={14} />}
              <span>{copiedPack ? 'Copied' : 'Copy Markdown'}</span>
            </button>
          </div>
          <div className="panel-body" style={{ padding: 16 }}>
            <div className="lobe-pill-row" style={{ marginBottom: 12 }}>
              <span className="lobe-pill" style={{ backgroundColor: 'var(--cyan-soft)', color: 'var(--cyan)' }}>
                {contextPack?.char_count ?? 0} chars
              </span>
              <span className="lobe-pill" style={{ backgroundColor: 'var(--blue-soft)', color: 'var(--blue)' }}>
                ~{contextPack?.token_estimate ?? 0} tokens
              </span>
              {contextPack?.updated_at && (
                <span className="tag-chip">
                  Updated {formatRelativeTime(contextPack.updated_at)}
                </span>
              )}
              {sectionList.map((sec) => (
                <span key={sec} className="tag-chip">
                  {sec}
                </span>
              ))}
            </div>

            <pre className="code-block">
              {contextPack?.markdown || 'Loading context pack...'}
            </pre>
          </div>
        </div>

        {/* MCP Configs Panel */}
        <div className="panel config-panel">
          <div className="panel-header">
            <div className="panel-title-wrap">
              {instructions ? <Monitor size={16} color="#67eef5" /> : <Terminal size={16} color="#c792ff" />}
              <h2 className="panel-title">{instructions ? currentTab + ' Desktop' : 'MCP configs'}</h2>
            </div>
            <button
              type="button"
              className="btn"
              disabled={!instructions && !currentConfig}
              onClick={handleCopyMcp}
            >
              {copiedMcp ? <Check size={14} color="#67eef5" /> : <Copy size={14} />}
              <span>{copiedMcp ? 'Copied' : instructions ? 'Copy instructions' : 'Copy JSON'}</span>
            </button>
          </div>

          <div className="panel-body" style={{ padding: 16 }}>
            <div className="filter-pill-group" style={{ marginBottom: 12 }}>
              {clientEntries.map((client) => (
                <button
                  key={client}
                  type="button"
                  className={`filter-pill ${currentTab === client ? 'active' : ''}`}
                  aria-pressed={currentTab === client}
                  onClick={() => { setCopiedMcp(false); setActiveClient(client); }}
                >
                  {client}
                </button>
              ))}
            </div>

            {instructions && (
              <div className="desktop-connection">
                <h3>Smart Auto-Memory <span>{enabled ? 'On' : 'Paused'}</span></h3>
                {!enabled && <p>Turn on Smart Auto-Memory in Settings to save facts.</p>}
                {currentTab === 'ChatGPT' ? (
                  <p>Local Work sessions can save directly through the Aion MCP server. For chats without local tools, use the steps below.</p>
                ) : (
                  <p>Gemini can suggest a fact in your chat. You choose which suggestions to save.</p>
                )}
                <ol>
                  <li>Copy the instructions above into a new {currentTab} chat.</li>
                  <li>When a confirmed fact appears, copy its JSON block.</li>
                  <li>Press <kbd>Ctrl</kbd> + <kbd>V</kbd> here or on Home to save it.</li>
                </ol>
                <p>Aion checks for duplicates and common sensitive details. Review each fact before pasting.</p>
                <details>
                  <summary>Instructions preview</summary>
                  <pre className="code-block">{instructions}</pre>
                </details>
                {currentConfig && (
                  <details>
                    <summary>Local stdio config for compatible clients</summary>
                    <button className="btn" type="button" onClick={() => onCopyText(formattedConfig, 'MCP config')}>
                      <Copy size={13} /> Copy JSON
                    </button>
                    <pre className="code-block">{formattedConfig}</pre>
                  </details>
                )}
              </div>
            )}
            {!instructions && mcpConfigs && (
              <div style={{ marginBottom: 10, fontFamily: 'var(--font-mono)', fontSize: 11.5, color: 'var(--text-muted)' }}>
                Vault: {mcpConfigs.vault_path} ({mcpConfigs.mode})
              </div>
            )}

            {!instructions && <pre className="code-block">{formattedConfig}</pre>}
          </div>
        </div>
      </div>
    </section>
  );
}
