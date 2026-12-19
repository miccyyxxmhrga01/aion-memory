import { useCallback, useEffect, useState, type FormEvent } from 'react';
import { Activity, Check, ChevronDown, Circle, CircleAlert, Pause, Play, Plus, Square, X } from 'lucide-react';
import '../styles/team.css';

interface Task {
  agent: string; phase: string; files: string[]; summary: string; status: string;
  revision: string; attempts: number; approved: boolean;
}
interface Job {
  id: string; spec: { project: string; objective: string; max_calls: number; max_repairs: number; budget_cents?: number };
  state: string; message: string; tasks: Task[]; checks: string[]; calls: number;
  revision: string; repairs: number; reserved_cents: number;
}
type Report = { online: boolean; jobs: Job[] };

async function teamRequest(data?: object) {
  const r = await fetch('/api/team', {
    method: data ? 'POST' : 'GET',
    headers: { 'Content-Type': 'application/json', 'X-Aion-Team': '1' },
    body: data ? JSON.stringify(data) : undefined,
  });
  const response = await r.json();
  if (!r.ok) throw new Error(response.detail || 'Could not reach the team runner.');
  return response;
}

function Step({ task }: { task: Task }) {
  const Icon = task.status === 'done' ? Check : task.status === 'active' ? Activity :
    task.status === 'failed' ? CircleAlert : Circle;
  return <details className={'team-step ' + task.status}>
    <summary>
      <Icon size={15} /><b>{task.phase}</b>
      <span>{task.phase === 'review' && task.status === 'done' ?
        (task.approved ? 'Approved' : 'Changes requested') : task.status}</span>
      <ChevronDown size={14} />
    </summary>
    <div>{task.files.join(', ')}</div>
    <p>{task.summary || 'Waiting for a result.'}</p>
    {task.revision && <code>{task.revision.slice(0, 10)}</code>}
  </details>;
}

export function TeamProjects() {
  const [report, setReport] = useState<Report>({ online: false, jobs: [] });
  const [selected, select] = useState('');
  const [error, setError] = useState('');
  const [offline, setOffline] = useState(false);
  const [busy, setBusy] = useState(false);
  const [creating, setCreating] = useState(false);
  const refresh = useCallback(async () => {
    try { setReport(await teamRequest()); setOffline(false); } catch { setOffline(true); }
  }, []);
  useEffect(() => {
    void refresh();
    const timer = window.setInterval(refresh, 3000);
    return () => window.clearInterval(timer);
  }, [refresh]);
  const job = report.jobs.find(j => j.id === selected) || report.jobs[0];
  const running = job && ['queued', 'running', 'paused', 'interrupted'].includes(job.state);
  const resume = job && ['paused', 'interrupted'].includes(job.state);
  const submit = async (data: object) => {
    setBusy(true); setError('');
    try {
      const result = await teamRequest(data);
      select(result.id); setCreating(false);
      await refresh();
    } catch (e) { setError(String(e instanceof Error ? e.message : e)); }
    finally { setBusy(false); }
  };
  const start = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const data = new FormData(event.currentTarget);
    const payload = Object.fromEntries([...data.entries()].filter(([,v]) => v !== ''));
    void submit(payload);
  };
  return <section className="team panel" aria-label="Background projects">
    <div className="team-heading">
      <h2>Agent team</h2>
      <span className="team-live">{offline ? 'Connection lost' : report.online ? 'Runner online' : 'On demand'}</span>
      <button className="btn" onClick={() => { setCreating(!creating); setError(''); }}>
        {creating ? <X size={15}/> : <Plus size={15}/>} {creating ? 'Cancel' : 'New run'}
      </button>
    </div>
    {creating && <form onSubmit={start}>
      <label>New folder in Aion-Work<input name="project" required maxLength={48} pattern="[A-Za-z0-9][A-Za-z0-9_\-]*" placeholder="TripPlanner" /></label>
      <label>Objective<textarea name="objective" required minLength={5} maxLength={4000} rows={3} placeholder="What should the team deliver? Include your acceptance criteria." /></label>
      <div className="team-limits">
        <label>Call limit<input type="number" name="max_calls" min={5} max={40} defaultValue={12} required /></label>
        <label>Repair rounds<input type="number" name="max_repairs" min={0} max={5} defaultValue={1} required /></label>
        <label>Budget (¢)<input type="number" name="budget_cents" min={1} max={100000} placeholder="Optional" /></label>
        <label>Reserve per call (¢)<input type="number" name="reserve_cents" min={1} max={100000} placeholder="Optional" /></label>
      </div>
      <p>Both providers receive the objective and generated files. Fill both cost fields to limit estimated spending. Provider charges may differ.</p>
      <button type="submit" className="btn btn-primary" disabled={busy}><Play size={14}/> Start background run</button>
    </form>}
    {error && <p role="alert">{error}</p>}
    {!creating && !job && <p>Start a project for Codex and Antigravity to build and review together.</p>}
    {!creating && job && <>
      <div className="team-heading">
        <select aria-label="Project run" value={job.id} onChange={e => select(e.target.value)}>
          {report.jobs.map(j => <option value={j.id} key={j.id}>{j.spec.project} · {j.state}</option>)}
        </select>
        <span>{job.calls} / {job.spec.max_calls} calls</span>
        <span>{job.repairs} / {job.spec.max_repairs} repairs</span>
        {job.spec.budget_cents && <span>{job.reserved_cents} / {job.spec.budget_cents}¢ reserved</span>}
        {running && <>
          <button disabled={busy} className="btn" onClick={() => submit({ key: job.id, action: resume ? 'resume' : 'pause' })}>
            {resume ? <Play size={14}/> : <Pause size={14}/>} {resume ? 'Resume' : 'Pause'}
          </button>
          <button disabled={busy} className="btn" onClick={() => { if (window.confirm('Stop this run and keep its checkpoints?')) void submit({ key: job.id, action: 'stop' }); }}><Square size={13}/> Stop</button>
        </>}
      </div>
      <p role="status" className={job.state}>{job.message}</p>
      <details><summary>Objective</summary><p>{job.spec.objective}</p></details>
      <div className="team-lanes">{['Codex', 'Antigravity'].map(agent =>
        <div key={agent}>
          <h3>{agent}</h3>
          {job.tasks.filter(t => t.agent === agent).map((task,i) => <Step task={task} key={job.id + i}/>)}
          {!job.tasks.some(t => t.agent === agent) && <p>Waiting for the plan</p>}
        </div>)}
      </div>
      <div className="team-heading">
        <details><summary>Checks ({job.checks.length})</summary>
          {job.checks.map(c => <p key={c}>{c}</p>)}
        </details>
        {job.revision && <code>Checkpoint {job.revision.slice(0,10)}</code>}
      </div>
    </>}
  </section>;
}
