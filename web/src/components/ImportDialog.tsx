import { useLayoutEffect, useRef, useState } from 'react';
import { AlertCircle, Check, FileInput, FileText, FileUp, LockKeyhole, X } from 'lucide-react';
import { ApiError, request } from '../api/client';
import '../styles/import.css';

interface Props {
  onClose: () => void;
  onSaved: (path: string) => void;
  enabled: boolean;
  onEnable: () => Promise<void>;
  busy: boolean;
}

interface Preview {
  entries: {
    role: 'user' | 'assistant' | 'other' | 'document';
    source: string;
    text: string;
  }[];
  truncated: boolean;
}

interface Result {
  status: 'created' | 'paused' | 'skipped' | 'duplicate' | 'review';
  path: string | null;
  reason?: string | null;
}

const categories = ['Decision', 'Preference', 'Setup', 'Lesson', 'Correction', 'Project'];
const accepted = '.txt,.md,.json,.pdf,.docx';

async function encode(file: File) {
  const bytes = new Uint8Array(await file.arrayBuffer());
  let binary = '';
  // Limit the argument count, even when a file reaches the full 4 MiB.
  for (let i = 0; i < bytes.length; i += 16384) {
    binary += String.fromCharCode(...bytes.subarray(i, i + 16384));
  }
  return btoa(binary);
}

function resultMessage(result: Result) {
  switch (result.status) {
    case 'paused':
      return 'Smart Auto-Memory is paused. Your fact is still a draft.';
    case 'duplicate':
      return 'This fact is already in your shared vault. Aion kept the existing note.';
    case 'review':
      return 'A similar note exists. Check Memories before saving a new fact. The original is unchanged.';
    case 'skipped':
      return result.reason === 'private or unsuitable content'
        ? 'The privacy filter blocked this fact. Leave out secrets, contact details, links and chat messages.'
        : 'Aion needs one confirmed fact. Check the title and remove questions or tentative wording.';
    default:
      return 'Aion could not confirm the save. Check Memories before trying again.';
  }
}

export function ImportDialog({ onClose, onSaved, enabled, onEnable, busy }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const picker = useRef<HTMLInputElement>(null);
  const previewRequest = useRef<AbortController>();
  const [preview, setPreview] = useState<Preview & { name: string }>();
  const [selected, setSelected] = useState(0);
  const [dragging, setDragging] = useState(false);
  const [reading, setReading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [enabling, setEnabling] = useState(false);
  const [paused, setPaused] = useState(false);
  const [message, setMessage] = useState('');
  const [title, setTitle] = useState('');
  const [fact, setFact] = useState('');
  const [category, setCategory] = useState(categories[0]);
  const [project, setProject] = useState('');
  const [approved, setApproved] = useState(false);
  const locked = busy || saving || enabling;
  const canApprove = enabled && !paused;
  const projectRequired = category === 'Project';
  const words = fact.trim().split(/\s+/).length;
  const valid = title.trim() && fact.trim().length >= 14 && words >= 3 &&
    !/[\n\r]/.test(fact.trim()) && (!projectRequired || project.trim());

  useLayoutEffect(() => {
    const panel = dialog.current!;
    panel.showModal();
    panel.querySelector<HTMLButtonElement>('.import-drop button')?.focus();
    return () => {
      previewRequest.current?.abort();
      panel.close();
    };
  }, []);

  useLayoutEffect(() => {
    const choice = dialog.current?.querySelector<HTMLInputElement>('.import-excerpts input:checked');
    choice?.focus();
  }, [preview]);

  function revise() {
    setApproved(false);
    setMessage('');
  }

  async function read(files: FileList | null) {
    setDragging(false);
    if (locked || reading || !files?.length) return;
    revise();
    if (files.length !== 1) return setMessage('Choose just one file to review.');
    const file = files[0];
    const extension = file.name.slice(file.name.lastIndexOf('.')).toLowerCase();
    if (!accepted.split(',').includes(extension)) {
      return setMessage('Choose a TXT, MD, JSON, PDF or DOCX file.');
    }
    if (file.size < 1 || file.size > 4 * 1024 * 1024) {
      return setMessage('Choose a nonempty file up to 4 MiB.');
    }
    const controller = new AbortController();
    previewRequest.current = controller;
    setReading(true);
    try {
      const content = await encode(file);
      if (controller.signal.aborted) return;
      // Keep the actual filename in the dialog. The reader needs only the format.
      const data = await request<Preview>('/api/desktop/import/preview', {
        method: 'POST', signal: controller.signal,
        body: JSON.stringify({ name: 'selection' + extension, content }),
      });
      if (controller.signal.aborted) return;
      setSelected(0);
      setTitle('');
      setFact('');
      setProject('');
      setCategory(categories[0]);
      setPreview({ ...data, name: file.name });
    } catch (error) {
      if (!controller.signal.aborted) {
        setMessage(error instanceof ApiError ? error.detail : 'Could not read the file. Try another file.');
      }
    } finally {
      if (!controller.signal.aborted) setReading(false);
    }
  }

  async function enable() {
    setEnabling(true);
    revise();
    try {
      await onEnable();
      setPaused(false);
    } catch {
      setMessage('Could not enable Smart Auto-Memory. Check Settings and try again.');
    } finally {
      setEnabling(false);
    }
  }

  async function save() {
    if (!preview || !approved || !valid || !canApprove || locked || reading) return;
    setSaving(true);
    revise();
    try {
      const result = await request<Result>('/api/desktop/import/promote', {
        method: 'POST',
        body: JSON.stringify({
          approved: true, source: preview.entries[selected].source,
          title: title.trim(), fact: fact.trim(), category: category.toLowerCase(),
          project: project.trim() || null,
        }),
      });
      if (result.status === 'created' && result.path) {
        onSaved(result.path);
      } else {
        if (result.status === 'paused') setPaused(true);
        setMessage(resultMessage(result));
      }
    } catch (error) {
      setMessage(error instanceof ApiError ? error.detail :
        'Could not confirm the save. Check Memories before trying again.');
    } finally {
      setSaving(false);
    }
  }

  return (
    <dialog ref={dialog} className="import-dialog" data-review={!!preview} spellCheck={false}
      aria-labelledby="import-title"
      onCancel={event => { event.preventDefault(); if (!locked) onClose(); }}
      onDragOver={event => {
        event.preventDefault();
        if (!preview && !reading) setDragging(true);
      }}
      onDragLeave={event => {
        if (!(event.relatedTarget instanceof Node && event.currentTarget.contains(event.relatedTarget))) {
          setDragging(false);
        }
      }}
      onDrop={event => {
        event.preventDefault();
        if (!preview) void read(event.dataTransfer.files);
      }}>
      <header className="import-header">
        <FileInput size={20} aria-hidden="true" />
        <h2 id="import-title">Import a memory</h2>
        <button className="bar-icon" type="button" onClick={onClose} aria-label="Close import"
          disabled={locked}><X size={18} /></button>
      </header>
      <input ref={picker} type="file" accept={accepted} hidden
        onChange={event => {
          void read(event.currentTarget.files);
          event.currentTarget.value = '';
        }}/>
      {!preview ? (
        <section className="import-start">
          <div className="import-drop" data-dragging={dragging}>
            <div className="import-symbol" aria-hidden="true">
              <FileUp size={34} strokeWidth={1.45} />
            </div>
            <h3>{dragging ? 'Drop to preview' : 'Drop a file here'}</h3>
            <p>TXT, Markdown, JSON chat exports, PDF or DOCX<br/>Up to 4 MiB and 40 PDF pages</p>
            <button type="button" className="bar-new" disabled={reading || locked}
              onClick={() => picker.current?.click()}>{reading ? 'Reading file…' : 'Choose file'}</button>
          </div>
          <p className="import-privacy"><LockKeyhole size={15} aria-hidden="true" />
            Aion reads the file on this device. Only the fact you approve goes into shared memory.</p>
        </section>
      ) : (
        <div className="import-review">
          <section className="import-source" aria-label="Source preview">
            <div className="import-file">
              <FileText size={16} aria-hidden="true" />
              <b dir="auto" title={preview.name}>{preview.name}</b>
              <button type="button" disabled={locked || reading} onClick={() => picker.current?.click()}>
                {reading ? 'Reading file…' : 'Change file'}
              </button>
            </div>
            <p id="import-instructions">
              {preview.truncated ? 'Partial preview. ' : ''}
              {preview.entries.length > 1 ? 'Choose an excerpt to credit as the source.' : 'Source excerpt'}
            </p>
            <div className="import-excerpts" role="radiogroup" aria-labelledby="import-instructions">
              {preview.entries.map((entry, i) => (
                <label key={i} data-role={entry.role} data-selected={selected === i}>
                  <input type="radio" name="excerpt" aria-label={entry.source + ', excerpt ' + (i + 1)}
                    disabled={locked || reading} checked={selected === i}
                    onChange={() => { setSelected(i); revise(); }} />
                  <strong>{entry.source}</strong>
                  <span dir="auto">{entry.text}</span>
                </label>
              ))}
            </div>
          </section>
          <fieldset className="import-draft" disabled={locked || reading} aria-label="Shared memory">
            <label>Title
              <input className="input" value={title} maxLength={80} required autoComplete="off"
                placeholder="A short topic" onChange={e => { setTitle(e.target.value); revise(); }} />
            </label>
            <div>
              <label htmlFor="import-fact">Fact</label>
              <textarea className="textarea" id="import-fact" rows={3} maxLength={600}
                required value={fact} aria-describedby="import-hint" autoComplete="off" spellCheck={false}
                placeholder="Summarize one confirmed fact in your own words."
                onChange={e => { setFact(e.target.value); revise(); }} />
              <div className="import-hint" id="import-hint">
                <span>{/[\n\r]/.test(fact.trim()) ? 'Keep the fact on one line.' :
                  'At least 3 words and 14 characters.'}</span>
                <span>{fact.length}/600</span>
              </div>
            </div>
            <div className="form-grid">
              <label>Category
                <select className="select" value={category}
                  onChange={e => { setCategory(e.target.value); revise(); }}>
                  {categories.map(label => <option key={label}>{label}</option>)}
                </select>
              </label>
              <label>Project
                <input className="input" value={project} autoComplete="off" maxLength={80}
                  required={projectRequired} placeholder={projectRequired ? 'Required' : 'Optional'}
                  onChange={e => { setProject(e.target.value); revise(); }} />
              </label>
            </div>
            {canApprove ? (
              <label className="import-check">
                <input type="checkbox" checked={approved} disabled={!valid}
                  onChange={e => setApproved(e.target.checked)} />
                I reviewed this fact and approve sharing it with connected assistants.
              </label>
            ) : (
              <div className="import-enable">
                <p>Saving is paused. Enabling Smart Auto-Memory also lets connected assistants save
                  confirmed facts and milestones. You can pause it again in Settings.</p>
                <button type="button" className="btn btn-primary" onClick={enable}>
                  {enabling ? 'Enabling…' : 'Enable Smart Auto-Memory'}
                </button>
              </div>
            )}
          </fieldset>
        </div>
      )}
      {message && <p className="import-message" role="alert">
        <AlertCircle size={16} aria-hidden="true"/>{message}
      </p>}
      {preview && (
        <footer className="import-footer">
          <p className="import-privacy"><LockKeyhole size={14} aria-hidden="true"/>
            The preview clears when you close this window.</p>
          <button type="button" className="btn" onClick={onClose} disabled={locked}>Cancel</button>
          <button type="button" className="bar-new" onClick={save}
            disabled={!approved || !valid || !canApprove || reading || locked}>
            <Check size={16} aria-hidden="true" />{saving ? 'Saving…' : 'Save fact'}
          </button>
        </footer>
      )}
    </dialog>
  );
}
