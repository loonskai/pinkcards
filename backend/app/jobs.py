"""In-process background job registry with cooperative cancel and concurrency rules (ADR 0002)."""
from __future__ import annotations

import threading
import uuid
from dataclasses import dataclass, field
from typing import Any, Callable

from .store.db import now

BATCH_KINDS = frozenset({"sync", "approve", "push", "export"})
NON_CANCELLABLE_KINDS = frozenset({"push", "export"})


class JobConflictError(Exception):
    """Raised when a conflicting job is already running (mapped to HTTP 409)."""


class JobCancelled(Exception):
    """Internal signal raised by a worker to abort a cancelled job cleanly."""


@dataclass
class Job:
    id: str
    kind: str
    card_id: int | None = None
    status: str = "running"  # running | done | cancelled | failed
    cancellable: bool = True
    cancel_requested: bool = False
    phase: str = ""
    done: int = 0
    total: int = 0
    current_item: str | None = None
    result: Any = None
    error: str | None = None
    started_at: str = field(default_factory=now)
    _cancel_event: threading.Event = field(default_factory=threading.Event, repr=False)

    def to_dict(self) -> dict[str, Any]:
        return {
            "id": self.id,
            "kind": self.kind,
            "card_id": self.card_id,
            "status": self.status,
            "cancellable": self.cancellable,
            "cancel_requested": self.cancel_requested,
            "phase": self.phase,
            "done": self.done,
            "total": self.total,
            "current_item": self.current_item,
            "result": self.result,
            "error": self.error,
            "started_at": self.started_at,
        }


class JobHandle:
    """Passed to job worker functions to report progress and check for cancellation."""

    def __init__(self, registry: JobRegistry, job: Job):
        self._reg = registry
        self._job = job

    def progress(self, phase: str, done: int = 0, total: int = 0, current_item: str | None = None) -> None:
        with self._reg._lock:
            self._job.phase = phase
            self._job.done = done
            self._job.total = total
            self._job.current_item = current_item

    def is_cancelled(self) -> bool:
        return self._job._cancel_event.is_set()


class JobRegistry:
    def __init__(self):
        self._lock = threading.Lock()
        self._jobs: dict[str, Job] = {}

    def start(self, kind: str, fn: Callable[[JobHandle], Any], *, card_id: int | None = None,
              cancellable: bool | None = None, initial_phase: str = "Starting") -> Job:
        if cancellable is None:
            cancellable = kind not in NON_CANCELLABLE_KINDS
        with self._lock:
            for existing in self._jobs.values():
                if existing.status != "running":
                    continue
                if kind in BATCH_KINDS and existing.kind in BATCH_KINDS:
                    raise JobConflictError(f"Another {existing.kind} job is already running")
                if card_id is not None and existing.card_id == card_id:
                    raise JobConflictError(f"A {existing.kind} job is already running for card #{card_id}")
            job = Job(
                id=uuid.uuid4().hex[:12],
                kind=kind,
                card_id=card_id,
                cancellable=cancellable,
                phase=initial_phase,
            )
            self._jobs[job.id] = job

        handle = JobHandle(self, job)
        t = threading.Thread(target=self._run, args=(job, handle, fn), daemon=True, name=f"job-{kind}-{job.id}")
        t.start()
        return job

    def _run(self, job: Job, handle: JobHandle, fn: Callable[[JobHandle], Any]) -> None:
        try:
            res = fn(handle)
        except JobCancelled:
            with self._lock:
                job.status = "cancelled"
                job.result = None
            return
        except Exception as e:  # noqa: BLE001
            with self._lock:
                if job._cancel_event.is_set() and job.kind not in BATCH_KINDS:
                    job.status = "cancelled"
                    job.result = None
                else:
                    job.status = "failed"
                    job.error = str(e) or type(e).__name__
            return

        with self._lock:
            if job._cancel_event.is_set():
                job.status = "cancelled"
                # Batch jobs keep their partial report; single-card jobs discard their result
                job.result = res if job.kind in BATCH_KINDS else None
            else:
                job.status = "done"
                job.result = res

    def get(self, job_id: str) -> dict[str, Any] | None:
        with self._lock:
            j = self._jobs.get(job_id)
            return j.to_dict() if j else None

    def list_active(self) -> list[dict[str, Any]]:
        with self._lock:
            return [j.to_dict() for j in self._jobs.values() if j.status == "running"]

    def cancel(self, job_id: str) -> dict[str, Any]:
        with self._lock:
            j = self._jobs.get(job_id)
            if not j:
                raise KeyError(f"job {job_id!r} not found")
            if not j.cancellable:
                raise ValueError(f"{j.kind} jobs cannot be cancelled")
            if j.status == "running":
                j.cancel_requested = True
                j._cancel_event.set()
            return j.to_dict()

    def wait(self, job_id: str, timeout: float = 10.0) -> dict[str, Any]:
        """Helper for tests: wait until a job is no longer running."""
        import time

        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            j = self.get(job_id)
            if j and j["status"] != "running":
                return j
            time.sleep(0.01)
        raise TimeoutError(f"job {job_id} did not finish within {timeout}s")
