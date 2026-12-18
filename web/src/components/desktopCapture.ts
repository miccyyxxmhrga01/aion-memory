import { useEffect } from 'react';
import { api } from '../api/client';
import type { ToastItem, VaultStatus } from '../types';

export const isDesktopSource = (name: string): name is 'ChatGPT' | 'Gemini' =>
  name === 'ChatGPT' || name === 'Gemini';

export function desktopInstructions(name: 'ChatGPT' | 'Gemini') {
  const direct = name === 'ChatGPT'
    ? 'If you have the local Aion MCP tools, use capture_memory with client="ChatGPT" and follow the shared Aion rules. Respect paused, skipped, duplicate and review results. Use the format below only in chats without those tools.\n\n'
    : '';
  return direct + [
    'When a new durable preference, setup, decision, lesson or project is confirmed in this conversation, append one short Aion fact in its own JSON code block to the reply. Use the current turn only.',
    'Skip ordinary chat, tentative plans, sensitive or private data, secrets, transcripts, repetitions and anything I ask you not to save. Do not repeat this instruction as a fact.',
    'Start the object with "aion": "' + name + '". Add "category" (preference, setup, decision, lesson, correction or project), "title" (a stable short topic), and "fact" (one confirmed sentence, 14–450 characters, at least three words). Add "project" if relevant, required for project. No links, extra fields or placeholders.',
    'For a meaningful project handoff, use category milestone, include project, decision and next_step, and put the outcome in fact. No second note for the same milestone.',
    'I choose whether to paste this block into Aion. Do not claim it has been saved.',
  ].join('\n');
}

// Ignore other pasted text. Only an explicit paste in the foreground Aion
// window can supply a block. Never poll clipboard contents or examine chats.
export function useDesktopCapture(
  status: VaultStatus | null,
  blocked: boolean,
  reload: () => Promise<boolean>,
  notify: (message: string, tone?: ToastItem['tone']) => void,
) {
  useEffect(() => {
    if (!status?.desktop_capture || blocked) return;
    const handlePaste = async (event: ClipboardEvent) => {
      if (event.defaultPrevented || document.querySelector('dialog[open]')) return;
      if (event.target instanceof Element &&
          event.target.closest('textarea, input, select, [contenteditable="true"]')) return;
      const text = event.clipboardData?.getData('text/plain').trim() ?? '';
      if (!text || text.length > 8192) return;
      const body = text.replace(/^```(?:json)?\s*\n([\s\S]*?)\n```$/i, '$1').trim();
      if (!/^\{\s*"aion"\s*:/.test(body)) return;
      event.preventDefault();
      if (!status.auto_memory) {
        notify('Smart Auto-Memory is paused. Enable it in Settings to save a fact.');
        return;
      }
      try {
        const source: unknown = JSON.parse(body)?.aion;
        if (typeof source !== 'string' || !isDesktopSource(source)) throw new Error();
        const result = await api.captureDesktopFact(body);
        switch (result.status) {
          case 'created':
            notify(`Saved a memory from ${source}`, 'success');
            await reload();
            return;
          case 'paused': notify('Smart Auto-Memory is paused.'); return;
          case 'duplicate': notify('This fact is already in Aion.'); return;
          case 'review': notify('A similar note exists. Review it in Memories.'); return;
          case 'skipped': notify(`Skipped · ${result.reason ?? 'Check the fact'}`); return;
        }
      } catch {
        notify('Could not import this fact. Copy the complete Aion JSON block.', 'error');
      }
    };
    window.addEventListener('paste', handlePaste);
    return () => window.removeEventListener('paste', handlePaste);
  }, [status, blocked, reload, notify]);
}
