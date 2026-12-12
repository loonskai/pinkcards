import { useCallback, useEffect, useState } from "react";
import { api, Card, Job, Status } from "./api";
import { CardView } from "./CardView";
import { SettingsView } from "./SettingsView";
import { useJobs } from "./useJobs";

const FILTERS = [
  { id: "generated", label: "Generated" }, { id: "flagged", label: "Flagged" },
  { id: "approved", label: "Approved" }, { id: "failed", label: "Failed" },
  { id: "rejected", label: "Rejected" }, { id: "unsupported", label: "Unsupported" },
  { id: "exported", label: "Exported" },
];

const JOB_LABELS: Record<string, string> = {
  sync: "Sync",
  approve: "Approve",
  push: "Push",
  export: "Export .apkg",
};

function formatJobSummary(j: Job): string {
  const label = JOB_LABELS[j.kind] ?? j.kind;
  if (j.status === "failed") return `${label} failed: ${j.error ?? "unknown error"}`;
  if (j.status === "cancelled") {
    return j.result ? `${label} (cancelled): ${JSON.stringify(j.result)}` : `${label} cancelled.`;
  }
  return `${label}: ${JSON.stringify(j.result)}`;
}

export default function App() {
  const [view, setView] = useState<"cards" | "settings">("cards");
  const [status, setStatus] = useState<Status | null>(null);
  const [filter, setFilter] = useState("generated");
  const [cards, setCards] = useState<Card[]>([]);
  const [unsupported, setUnsupported] = useState<any[]>([]);
  const [sel, setSel] = useState<Set<number>>(new Set());
  const [confirmBusy, setConfirmBusy] = useState(false);
  const [msg, setMsg] = useState<string>("");
  const [tab, setTab] = useState<string>(() => localStorage.getItem("lang-tab") ?? "");

  const loadStatus = useCallback(() => api.status().then(setStatus).catch((e) => setMsg(String(e))), []);
  const load = useCallback(async () => {
    if (filter === "unsupported") { setUnsupported(await api.unsupported()); setCards([]); return; }
    const q: Record<string, string> = filter === "flagged" ? { status: "generated", flagged: "true" } : { status: filter };
    setCards(await api.cards(q)); setSel(new Set());
  }, [filter]);

  const onReattachedJobDone = useCallback((j: Job) => {
    setMsg(formatJobSummary(j));
    void load();
    loadStatus();
  }, [load, loadStatus]);

  const { batchJob, cardJob, jobByKind, start: startJob, cancel: cancelJob } = useJobs(onReattachedJobDone);

  useEffect(() => { load().catch((e) => setMsg(String(e))); }, [load]);
  useEffect(() => { loadStatus(); const t = setInterval(loadStatus, 15000); return () => clearInterval(t); }, [loadStatus]);

  const startBatch = async (name: string, fn: () => Promise<{ job_id: string }>) => {
    setMsg("");
    try {
      await startJob(fn(), (j) => {
        setMsg(formatJobSummary(j));
        void load();
        loadStatus();
      });
    } catch (e) {
      setMsg(`${name} failed: ${e}`);
    }
  };

  const confirmExport = async () => {
    setConfirmBusy(true); setMsg("");
    try { const r = await api.confirmExport(); setMsg(`Confirm import: ${JSON.stringify(r)}`); }
    catch (e) { setMsg(`Confirm import failed: ${e}`); }
    setConfirmBusy(false); await load(); loadStatus();
  };

  const batchBusy = !!batchJob || confirmBusy;
  const unsupportedLang = (n: any) => String(n.status_reason ?? "").replace("language:", "") || "?";
  const langOf = (c: Card) => c.language ?? "?";
  const items: { lang: string }[] = filter === "unsupported"
    ? unsupported.map((n) => ({ lang: unsupportedLang(n) })) : cards.map((c) => ({ lang: langOf(c) }));
  const counts = items.reduce<Record<string, number>>((a, i) => { a[i.lang] = (a[i.lang] ?? 0) + 1; return a; }, {});
  const langs = Object.keys(counts).sort((a, b) => (a === "?" ? 1 : b === "?" ? -1 : a.localeCompare(b)));
  const activeTab = langs.includes(tab) ? tab : langs[0] ?? "";
  const pickTab = (l: string) => { setTab(l); localStorage.setItem("lang-tab", l); setSel(new Set()); window.scrollTo({ top: 0 }); };
  const visible = cards.filter((c) => langOf(c) === activeTab);
  const selectable = visible.filter((c) => c.status === "generated" && c.validation_errors.length === 0);
  const allSelected = selectable.length > 0 && selectable.every((c) => sel.has(c.id));
  const toggleAll = () => setSel(allSelected ? new Set() : new Set(selectable.map((c) => c.id)));
  const toggle = (id: number) => setSel((s) => { const n = new Set(s); n.has(id) ? n.delete(id) : n.add(id); return n; });
  const replace = (c: Card) => setCards((cs) => cs.map((x) => (x.id === c.id ? c : x)));

  const pct = batchJob && batchJob.total > 0 ? Math.min(100, Math.round((batchJob.done / batchJob.total) * 100)) : null;

  return (
    <div className="app">
      <header className="statusbar">
        <div className="status-pills">
          {status && Object.entries(status.checks).map(([k, c]) => (
            <span key={k} className={"pill " + (c.ok ? "ok" : "bad")} title={c.message}>
              {c.label}: {c.ok ? "ok" : "down"}
            </span>
          ))}
        </div>
        <div className="view-toggle" role="tablist">
          <button className={view === "cards" ? "active" : ""} onClick={() => setView("cards")}>Cards</button>
          <button className={view === "settings" ? "active" : ""} onClick={() => setView("settings")}>Settings</button>
        </div>
      </header>

      {view === "settings" ? (
        <SettingsView
          sampleJob={jobByKind("tts_sample")}
          onStartJob={startJob}
          onCancelJob={cancelJob}
          onChanged={() => { loadStatus(); void load(); }}
        />
      ) : (
        <>
          <div className="toolbar">
            <button disabled={!status?.sync.enabled || batchBusy} title={status?.sync.reason ?? ""}
              onClick={() => startBatch("Sync", api.sync)}>
              {batchJob?.kind === "sync" ? "Syncing…" : "Sync"}
            </button>
            <button disabled={!status?.push.enabled || batchBusy} title={status?.push.reason ?? ""}
              onClick={() => startBatch("Push", api.push)}>
              {batchJob?.kind === "push" ? "Pushing…" : "Push to Anki"}
            </button>
            <button disabled={batchBusy} onClick={() => startBatch("Export .apkg", api.exportApkg)}>
              {batchJob?.kind === "export" ? "Exporting…" : "Export .apkg"}
            </button>
            <button disabled={batchBusy} onClick={confirmExport}>Confirm .apkg imported</button>
            {status && !status.sync.enabled && <span className="reason">Sync disabled: {status.sync.reason}</span>}
            {status && !status.push.enabled && <span className="reason">Push disabled: {status.push.reason}</span>}
          </div>

          {batchJob && (
            <div className="job-bar">
              <div className="job-bar-head">
                <span>
                  <span className="spinner" />
                  <b>{batchJob.phase || JOB_LABELS[batchJob.kind] || batchJob.kind}</b>
                  {batchJob.total > 0 && ` ${batchJob.done}/${batchJob.total}`}
                  {batchJob.current_item && <span className="muted"> · {batchJob.current_item}</span>}
                </span>
                {batchJob.cancellable && (
                  <button
                    className="danger"
                    disabled={batchJob.cancel_requested}
                    onClick={() => cancelJob(batchJob.id)}
                  >
                    {batchJob.cancel_requested ? "Cancelling…" : "Cancel"}
                  </button>
                )}
              </div>
              <div className="progress-track">
                <div
                  className={"progress-fill" + (pct === null ? " indeterminate" : "")}
                  style={pct !== null ? { width: `${pct}%` } : undefined}
                />
              </div>
            </div>
          )}

          {msg && <div className="msg">{msg}</div>}

          <nav className="filters">
            {FILTERS.map((f) => <button key={f.id} className={f.id === filter ? "active" : ""} onClick={() => setFilter(f.id)}>{f.label}</button>)}
            {sel.size > 0 && (
              <button className="primary" disabled={batchBusy} onClick={() => startBatch("Approve", () => api.approve([...sel]))}>
                Approve selected ({sel.size})
              </button>
            )}
          </nav>

          {langs.length > 0 && (
            <div className="tabs" role="tablist">
              {langs.map((l) => (
                <button key={l} role="tab" aria-selected={l === activeTab} className={"tab" + (l === activeTab ? " active" : "")}
                  onClick={() => pickTab(l)}>
                  {l === "?" ? "Unknown" : l.toUpperCase()} <span className="count">{counts[l]}</span>
                </button>
              ))}
            </div>
          )}
          {filter !== "unsupported" && selectable.length > 0 && (
            <label className="selectall"><input type="checkbox" checked={allSelected} onChange={toggleAll} /> Select all valid in {activeTab.toUpperCase()} ({selectable.length})</label>
          )}
          {filter === "unsupported" && unsupported.filter((n) => unsupportedLang(n) === activeTab).map((n) => (
            <div key={n.id} className="card"><b>{n.text}</b> <span className="muted">{n.status_reason} · {n.book_title ?? "Notes"}</span></div>
          ))}
          {visible.map((c) => (
            <CardView
              key={c.id}
              card={c}
              selected={sel.has(c.id)}
              activeJob={cardJob(c.id)}
              batchBusy={batchBusy}
              onToggle={() => toggle(c.id)}
              onChange={replace}
              onReload={load}
              onMsg={setMsg}
              onStartJob={startJob}
              onCancelJob={cancelJob}
            />
          ))}
          {!langs.length && <p className="muted">Nothing here.</p>}
        </>
      )}
    </div>
  );
}
