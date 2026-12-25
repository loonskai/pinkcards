import mascotThinking from "../assets/brand/mascot-thinking.svg";
import { Job } from "../api";

const JOB_LABELS: Record<string, string> = {
  sync: "Sync",
  approve: "Approve",
  push: "Push",
  export: "Export .apkg",
};

type JobPanelProps = {
  job: Job;
  onCancel: (id: string) => void;
};

export function JobPanel({ job, onCancel }: JobPanelProps) {
  const pct = job.total > 0 ? Math.min(100, Math.round((job.done / job.total) * 100)) : null;
  const title = job.phase || JOB_LABELS[job.kind] || job.kind;

  return (
    <section className="job-panel" aria-live="polite" aria-label="Running job">
      <img src={mascotThinking} alt="" className="card-mascot job-mascot" />
      <div className="job-panel-head">
        <div className="job-panel-title">
          <span className="spinner" />
          <strong>{title}</strong>
          {job.total > 0 && (
            <span className="job-count">{job.done}/{job.total}</span>
          )}
        </div>
        {job.cancellable && (
          <button
            type="button"
            className="pill-btn destructive small"
            disabled={job.cancel_requested}
            onClick={() => onCancel(job.id)}
          >
            {job.cancel_requested ? "Cancelling…" : "Cancel"}
          </button>
        )}
      </div>

      <div className="progress-track" role="progressbar" aria-valuenow={pct ?? undefined} aria-valuemin={0} aria-valuemax={100}>
        <div
          className={"progress-fill" + (pct === null ? " indeterminate" : "")}
          style={pct !== null ? { width: `${pct}%` } : undefined}
        />
      </div>

      {job.current_item && (
        <div className="job-current-item">
          <span>{job.current_item}</span>
        </div>
      )}
    </section>
  );
}
