import { useCallback, useEffect, useState } from "react";
import { api, Card, Job, Status } from "./api";
import { CardView } from "./CardView";
import { SettingsView } from "./SettingsView";
import { useJobs } from "./useJobs";
import { Sidebar } from "./components/Sidebar";
import { HeroActions } from "./components/HeroActions";
import { JobPanel } from "./components/JobPanel";
import { BannerState, ResultBanner } from "./components/ResultBanner";
import { FilterPills } from "./components/FilterPills";
import { LangTabs } from "./components/LangTabs";
import mascotSleepy from "./assets/brand/mascot-sleepy.svg";

const FILTERS = [
  { id: "generated", label: "Generated" },
  { id: "flagged", label: "Flagged" },
  { id: "approved", label: "Approved" },
  { id: "failed", label: "Failed" },
  { id: "rejected", label: "Rejected" },
  { id: "unsupported", label: "Unsupported" },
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

function batchJobHasFailures(j: Job): boolean {
  if (j.status !== "done") return true;
  const r = j.result;
  if (!r || typeof r !== "object") return false;
  if (typeof r.failed === "number" && r.failed > 0) return true;
  if (Array.isArray(r.errors) && r.errors.length > 0) return true;
  if (r.refused && typeof r.refused === "object" && Object.keys(r.refused).length > 0) return true;
  if (typeof r.audio_failed === "number" && r.audio_failed > 0) return true;
  return false;
}

function bannerForJob(j: Job): BannerState {
  const text = formatJobSummary(j);
  if (j.status === "failed") return { text, tone: "error" };
  if (j.status === "cancelled") return { text, tone: "info" };
  return { text, tone: batchJobHasFailures(j) ? "info" : "success" };
}

export default function App() {
  const [view, setView] = useState<"cards" | "settings">("cards");
  const [status, setStatus] = useState<Status | null>(null);
  const [filter, setFilter] = useState("generated");
  const [cards, setCards] = useState<Card[]>([]);
  const [unsupported, setUnsupported] = useState<any[]>([]);
  const [sel, setSel] = useState<Set<number>>(new Set());
  const [confirmBusy, setConfirmBusy] = useState(false);
  const [banner, setBanner] = useState<BannerState | null>(null);
  const [tab, setTab] = useState<string>(() => localStorage.getItem("lang-tab") ?? "");

  const showError = useCallback((text: string) => setBanner({ text, tone: "error" }), []);
  const showMsg = useCallback((text: string) => {
    const lower = text.toLowerCase();
    const isErr = lower.includes("failed") || lower.includes("error") || lower.includes("conflict") || lower.includes("refused");
    setBanner({ text, tone: isErr ? "error" : "info" });
  }, []);

  const loadStatus = useCallback(() => api.status().then(setStatus).catch((e) => showError(String(e))), [showError]);
  const load = useCallback(async () => {
    if (filter === "unsupported") {
      setUnsupported(await api.unsupported());
      setCards([]);
      return;
    }
    const q: Record<string, string> = filter === "flagged" ? { status: "generated", flagged: "true" } : { status: filter };
    setCards(await api.cards(q));
    setSel(new Set());
  }, [filter]);

  const onReattachedJobDone = useCallback((j: Job) => {
    setBanner(bannerForJob(j));
    void load();
    loadStatus();
  }, [load, loadStatus]);

  const { batchJob, cardJob, jobByKind, start: startJob, cancel: cancelJob } = useJobs(onReattachedJobDone);

  useEffect(() => { load().catch((e) => showError(String(e))); }, [load, showError]);
  useEffect(() => { loadStatus(); const t = setInterval(loadStatus, 15000); return () => clearInterval(t); }, [loadStatus]);

  const startBatch = async (name: string, fn: () => Promise<{ job_id: string }>) => {
    setBanner(null);
    try {
      await startJob(fn(), (j) => {
        setBanner(bannerForJob(j));
        void load();
        loadStatus();
      });
    } catch (e) {
      showError(`${name} failed: ${e}`);
    }
  };

  const confirmExport = async () => {
    setConfirmBusy(true);
    setBanner(null);
    try {
      const r = await api.confirmExport();
      setBanner({ text: `Confirm import: ${JSON.stringify(r)}`, tone: "info" });
    } catch (e) {
      showError(`Confirm import failed: ${e}`);
    }
    setConfirmBusy(false);
    await load();
    loadStatus();
  };

  const batchBusy = !!batchJob || confirmBusy;
  const unsupportedLang = (n: any) => String(n.status_reason ?? "").replace("language:", "") || "?";
  const langOf = (c: Card) => c.language ?? "?";
  const items: { lang: string }[] = filter === "unsupported"
    ? unsupported.map((n) => ({ lang: unsupportedLang(n) }))
    : cards.map((c) => ({ lang: langOf(c) }));
  const counts = items.reduce<Record<string, number>>((a, i) => { a[i.lang] = (a[i.lang] ?? 0) + 1; return a; }, {});
  const langs = Object.keys(counts).sort((a, b) => (a === "?" ? 1 : b === "?" ? -1 : a.localeCompare(b)));
  const activeTab = langs.includes(tab) ? tab : langs[0] ?? "";
  const pickTab = (l: string) => {
    setTab(l);
    localStorage.setItem("lang-tab", l);
    setSel(new Set());
    window.scrollTo({ top: 0 });
  };
  const visible = cards.filter((c) => langOf(c) === activeTab);
  const selectable = visible.filter((c) => c.status === "generated" && c.validation_errors.length === 0);
  const allSelected = selectable.length > 0 && selectable.every((c) => sel.has(c.id));
  const toggleAll = () => setSel(allSelected ? new Set() : new Set(selectable.map((c) => c.id)));
  const toggle = (id: number) => setSel((s) => { const n = new Set(s); n.has(id) ? n.delete(id) : n.add(id); return n; });
  const replace = (c: Card) => setCards((cs) => cs.map((x) => (x.id === c.id ? c : x)));

  return (
    <div className="app-shell">
      <Sidebar view={view} onSelectView={setView} status={status} />

      <main className="shell-main">
        {view === "settings" ? (
          <SettingsView
            sampleJob={jobByKind("tts_sample")}
            onStartJob={startJob}
            onCancelJob={cancelJob}
            onChanged={() => { loadStatus(); void load(); }}
          />
        ) : (
          <div className="cards-view">
            <HeroActions
              status={status}
              batchJob={batchJob}
              batchBusy={batchBusy}
              filter={filter}
              itemCount={items.length}
              onSync={() => startBatch("Sync", api.sync)}
              onPush={() => startBatch("Push", api.push)}
              onExport={() => startBatch("Export .apkg", api.exportApkg)}
              onConfirmExport={confirmExport}
            />

            {batchJob && (
              <JobPanel job={batchJob} onCancel={cancelJob} />
            )}

            {banner && (
              <ResultBanner banner={banner} onDismiss={() => setBanner(null)} />
            )}

            <FilterPills
              filters={FILTERS}
              active={filter}
              onSelect={setFilter}
              selectedCount={sel.size}
              batchBusy={batchBusy}
              onApproveSelected={() => startBatch("Approve", () => api.approve([...sel]))}
            />

            <LangTabs
              langs={langs}
              activeTab={activeTab}
              counts={counts}
              onSelect={pickTab}
            />

            {filter !== "unsupported" && selectable.length > 0 && (
              <label className="select-all-row">
                <input type="checkbox" checked={allSelected} onChange={toggleAll} />
                <span>
                  Select all valid in {activeTab === "?" ? "Unknown" : activeTab.toUpperCase()} ({selectable.length})
                </span>
              </label>
            )}

            {filter === "unsupported" && (
              <div className="unsupported-list">
                {unsupported.filter((n) => unsupportedLang(n) === activeTab).map((n) => (
                  <div key={n.id} className="soft-card unsupported-row">
                    <div className="unsupported-text">{n.text}</div>
                    <div className="unsupported-meta">
                      <span className="chip">{n.status_reason}</span>
                      <span className="muted">{n.book_title ?? "Notes"}</span>
                    </div>
                  </div>
                ))}
              </div>
            )}

            {filter !== "unsupported" && visible.length > 0 && (
              <div className="card-list">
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
                    onMsg={showMsg}
                    onStartJob={startJob}
                    onCancelJob={cancelJob}
                  />
                ))}
              </div>
            )}

            {!langs.length && (
              <div className="soft-card empty-state">
                <img src={mascotSleepy} alt="" className="card-mascot empty-mascot" />
                <p className="empty-state-text">Nothing here.</p>
              </div>
            )}
          </div>
        )}
      </main>
    </div>
  );
}
