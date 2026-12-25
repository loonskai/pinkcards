import mascotHello from "../assets/brand/mascot-hello.svg";
import { Job, Status } from "../api";
import { IconSync } from "./Icons";

type HeroActionsProps = {
  status: Status | null;
  batchJob: Job | null;
  batchBusy: boolean;
  filter: string;
  itemCount: number;
  onSync: () => void;
  onPush: () => void;
  onExport: () => void;
  onConfirmExport: () => void;
};

function headlineFor(filter: string, count: number): { lead: string; strong: string; tail: string } {
  const noun = filter === "unsupported" ? (count === 1 ? "note" : "notes") : (count === 1 ? "card" : "cards");
  switch (filter) {
    case "generated":
      return { lead: "Queue · ", strong: `${count} ${noun}`, tail: " to review" };
    case "flagged":
      return { lead: "Flagged · ", strong: `${count} ${noun}`, tail: count === 1 ? " needs a look" : " need a look" };
    case "approved":
      return { lead: "Approved · ", strong: `${count} ${noun}`, tail: " ready to push" };
    case "failed":
      return { lead: "Failed · ", strong: `${count} ${noun}`, tail: " to retry" };
    case "rejected":
      return { lead: "Rejected · ", strong: `${count} ${noun}`, tail: "" };
    case "unsupported":
      return { lead: "Unsupported · ", strong: `${count} ${noun}`, tail: " parked" };
    case "exported":
      return { lead: "Exported · ", strong: `${count} ${noun}`, tail: "" };
    default:
      return { lead: "", strong: `${count} ${noun}`, tail: "" };
  }
}

export function HeroActions({
  status,
  batchJob,
  batchBusy,
  filter,
  itemCount,
  onSync,
  onPush,
  onExport,
  onConfirmExport,
}: HeroActionsProps) {
  const h = headlineFor(filter, itemCount);
  const showHello = filter === "generated" && itemCount === 0 && !batchJob;
  const isSyncing = batchJob?.kind === "sync";
  const isPushing = batchJob?.kind === "push";
  const isExporting = batchJob?.kind === "export";

  return (
    <section className={"hero-card" + (showHello ? " has-mascot" : "")} aria-labelledby="hero-heading">
      {showHello && (
        <img src={mascotHello} alt="" className="card-mascot hero-mascot" />
      )}
      <div className="hero-copy">
        <h1 id="hero-heading" className="hero-headline">
          <span className="headline-light">{h.lead}</span>
          <strong className="headline-strong">{h.strong}</strong>
          {h.tail && <span className="headline-light">{h.tail}</span>}
        </h1>

        <div className="hero-secondary-actions">
          <button
            type="button"
            className="pill-btn secondary"
            disabled={!status?.push.enabled || batchBusy}
            title={status?.push.reason ?? ""}
            onClick={onPush}
          >
            {isPushing && <span className="spinner" />}
            {isPushing ? "Pushing…" : "Push to Anki"}
          </button>
          <button
            type="button"
            className="pill-btn secondary"
            disabled={batchBusy}
            onClick={onExport}
          >
            {isExporting && <span className="spinner" />}
            {isExporting ? "Exporting…" : "Export .apkg"}
          </button>
          <button
            type="button"
            className="pill-btn secondary"
            disabled={batchBusy}
            onClick={onConfirmExport}
          >
            Confirm .apkg imported
          </button>
        </div>

        {(status && (!status.sync.enabled || !status.push.enabled)) && (
          <div className="hero-reasons">
            {!status.sync.enabled && (
              <span className="reason-pill">Sync disabled: {status.sync.reason}</span>
            )}
            {!status.push.enabled && (
              <span className="reason-pill">Push disabled: {status.push.reason}</span>
            )}
          </div>
        )}
      </div>

      <div className="hero-primary-col">
        <button
          type="button"
          className="hero-sync-btn"
          disabled={!status?.sync.enabled || batchBusy}
          title={status?.sync.reason ?? ""}
          aria-label={isSyncing ? "Syncing…" : "Sync"}
          onClick={onSync}
        >
          {isSyncing ? (
            <span className="spinner spinner-light spinner-lg" />
          ) : (
            <IconSync size={30} />
          )}
          <span className="hero-sync-label">{isSyncing ? "Syncing…" : "Sync"}</span>
        </button>
      </div>
    </section>
  );
}
