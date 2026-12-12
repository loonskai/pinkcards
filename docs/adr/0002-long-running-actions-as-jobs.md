# 0002 — Long-running actions run as background jobs with polling

Status: accepted

## Context
Sync, Approve (TTS + stale-notes regeneration) and the per-card LLM actions are blocking HTTP requests. The UI only shows "Syncing…" and nothing can be cancelled.

## Decision
- One in-process job mechanism for every LLM/TTS action, plus Push and Export. Starting an action returns a `job_id`. The UI polls `GET /api/jobs/{id}` (~0.5–1 s) for `{kind, status, phase, done, total, current_item, result, error}`. Polling, not SSE/websockets, because it's simpler and enough for one local user.
- **Cancel is cooperative.** Batch jobs (Sync, Approve) stop at the next item boundary. The in-flight call finishes and its result is **kept**. Unprocessed items stay as they were (pending / unapproved). Nothing is rolled back.
- **Single-card jobs.** Cancel means the result is discarded when it arrives and the card stays unchanged. The call may still be billed.
- **Push / Export** report progress but can't be cancelled.
- **Concurrency.** At most one Sync or Approve job at a time, and they exclude each other. Card jobs may run in parallel on different cards, but only one per card. A conflicting start is refused with 409.
- The UI resumes showing a running job after a page reload (`GET /api/jobs?active=true`).

## Consequences
- Jobs live in memory. A backend restart loses job state, but the work already done is persisted per item.
- Service loops must check a cancel flag between items and report progress.
