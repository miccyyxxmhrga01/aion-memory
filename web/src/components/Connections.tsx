import { useEffect, useState } from 'react';
import { ArrowUpRight, Check, Copy, Radio } from 'lucide-react';
import { post } from './exploration';

type Related = {
  outgoing: string[];
  backlinks: string[];
  suggestions: { path: string; title: string; reasons: string[] }[];
};
const reason: Record<string, string> = {
  shared_terms: 'Similar wording',
  same_project: 'Same project',
  shared_tags: 'Shared tags',
  similar_meaning: 'Similar meaning',
};

export function Connections({
  path,
  open,
  link,
}: {
  path: string;
  open: (path: string) => void;
  link: (path: string) => void;
}) {
  const [data, setData] = useState<Related>();
  const [error, setError] = useState('');
  useEffect(() => {
    const controller = new AbortController();
    post<Related>('knowledge/related', { path }, controller.signal)
      .then(setData)
      .catch((e) => {
        if (!controller.signal.aborted) setError(e.message);
      });
    return () => controller.abort();
  }, [path]);
  const links = (paths: string[]) =>
    paths.map((p) => (
      <button className="lens-link" key={p} type="button" onClick={() => open(p)}>
        {p.split('/').pop()?.replace(/\.md$/, '')} <ArrowUpRight size={15} />
      </button>
    ));
  return (
    <section className="lens-connections" aria-label="Related memories">
      <h3>Related memories</h3>
      {error && <p role="alert">{error}</p>}
      {!data && !error && <p role="status">Looking for connections…</p>}
      {data && (
        <>
          {!!data.outgoing.length && (
            <>
              <h4>Links from here</h4>
              {links(data.outgoing)}
            </>
          )}
          {!!data.backlinks.length && (
            <>
              <h4>Links to this note</h4>
              {links(data.backlinks)}
            </>
          )}
          <h4>Suggested connections</h4>
          {!data.suggestions.length && <p>No other matching notes yet.</p>}
          {data.suggestions.map((v) => (
            <div className="lens-link-row" key={v.path}>
              <button className="lens-link" onClick={() => open(v.path)}>
                <span>
                  {v.title}
                  <small>{v.reasons.map((s) => reason[s] ?? s).join(' · ')}</small>
                </span>
              </button>
              <button
                className="btn"
                title="Review this link in the editor before saving"
                onClick={() => link(v.path)}
              >
                Add link
              </button>
            </div>
          ))}
        </>
      )}
    </section>
  );
}

type Live = { active: boolean; remaining: number; saved: number; pairing: string };
export function LiveCapture({ onChange }: { onChange: () => void }) {
  const [state, setState] = useState<Live>();
  const [error, setError] = useState('');
  const [pending, setPending] = useState(false);
  const [copied, setCopied] = useState(false);
  const [show, setShow] = useState(false);
  const update = async (op: string) => {
    setPending(true);
    setError('');
    try {
      const next = await post<Live>('live/' + op);
      setState(next);
      setShow(false);
      setCopied(false);
      onChange();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setPending(false);
    }
  };
  useEffect(() => {
    if (pending) return;
    const ctrl = new AbortController();
    const poll = () =>
      post<Live>('live/status', {}, ctrl.signal)
        .then((v) => {
          if (ctrl.signal.aborted) return;
          if (v.saved !== state?.saved) onChange();
          setState(v);
        })
        .catch((e) => {
          if (!ctrl.signal.aborted) setError(e.message);
        });
    void poll();
    const timer = setInterval(poll, 5000);
    return () => {
      clearInterval(timer);
      ctrl.abort();
    };
  }, [pending, state?.saved, onChange]);
  return (
    <section className="lens-live">
      <h2>
        <Radio size={18} /> Live capture
      </h2>
      <p>
        Pair an AI tab or a command-line client. New messages from both sides stay in this vault’s local
        source archive and are searchable until removed. Anyone with the code on this computer can send
        messages.
      </p>
      {error && <p role="alert">{error}</p>}
      {state?.active ? (
        <>
          <div className="lens-subhead">
            <b>Receiver on</b>{' '}
            <span>
              {state.saved} updates · {Math.ceil(state.remaining / 60)} min left
            </span>
            <button className="btn" disabled={pending} onClick={() => void update('stop')}>
              Stop receiver
            </button>
          </div>
          <div className="lens-subhead">
            <button
              className="btn btn-primary"
              onClick={async () => {
                try {
                  await navigator.clipboard.writeText(state.pairing);
                  setCopied(true);
                } catch {
                  setShow(true);
                }
              }}
            >
              {copied ? <Check size={15} /> : <Copy size={15} />} {copied ? 'Copied' : 'Copy pairing code'}
            </button>
            <button className="btn" onClick={() => setShow(!show)}>
              {show ? 'Hide' : 'Show'} code
            </button>
          </div>
          {show && <code>{state.pairing}</code>}
        </>
      ) : (
        <button className="btn btn-primary" disabled={pending} onClick={() => void update('start')}>
          Start local receiver
        </button>
      )}
      <h3>In Chrome or Edge</h3>
      <ol>
        <li>Load the unpacked Aion Live extension from the extension folder.</li>
        <li>
          Open ChatGPT, Claude, Gemini or Grok. Use the extension on the conversation you want to record.
        </li>
        <li>
          Paste your pairing code and start recording. Stop from the same extension. Earlier messages are
          skipped.
        </li>
      </ol>
      <h3>From a command line</h3>
      <p>
        Pipe new human and assistant turns as JSON lines into <code>python extension/relay.py</code>. The
        relay prompts for the code.
      </p>
      <p>
        The receiver stops after four hours, a vault switch or a server shutdown. It only accepts messages
        from this computer.
      </p>
    </section>
  );
}
