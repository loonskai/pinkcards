//! In-process background job registry with cooperative cancel and concurrency rules (ADR 0002).
//! Jobs run as tokio tasks; state lives in memory and is polled by the UI.

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde_json::{Value, json};

use crate::error::{Error, Result};
use crate::service::Hooks;
use crate::store::now;

pub const BATCH_KINDS: [&str; 4] = ["sync", "approve", "push", "export"];
pub const NON_CANCELLABLE_KINDS: [&str; 2] = ["push", "export"];

pub fn is_batch(kind: &str) -> bool {
    BATCH_KINDS.contains(&kind)
}

#[derive(Debug, Clone)]
struct Job {
    id: String,
    kind: String,
    card_id: Option<i64>,
    status: &'static str,
    cancellable: bool,
    cancel_requested: bool,
    phase: String,
    done: i64,
    total: i64,
    current_item: Option<String>,
    result: Value,
    error: Option<String>,
    started_at: String,
    cancel: Arc<AtomicBool>,
}

impl Job {
    fn to_dict(&self) -> Value {
        json!({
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
        })
    }
}

pub type JobFuture = Pin<Box<dyn Future<Output = Result<Value>> + Send>>;

/// Registry of jobs, in start order. Cheap to clone.
#[derive(Clone, Default)]
pub struct JobRegistry {
    jobs: Arc<Mutex<Vec<Job>>>,
}

impl JobRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Job>> {
        // a poisoned lock only means a panic happened while holding it; the data is still usable
        self.jobs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn with_job(&self, id: &str, f: impl FnOnce(&mut Job)) {
        if let Some(j) = self.lock().iter_mut().find(|j| j.id == id) {
            f(j);
        }
    }

    /// Start a job; `Err(Error::Conflict)` if a conflicting job is running. Returns the job's dictionary.
    pub fn start<F>(
        &self,
        kind: &str,
        card_id: Option<i64>,
        cancellable: Option<bool>,
        initial_phase: &str,
        f: F,
    ) -> Result<Value>
    where
        F: FnOnce(Hooks) -> JobFuture,
    {
        let cancellable = cancellable.unwrap_or(!NON_CANCELLABLE_KINDS.contains(&kind));
        let job = {
            let mut jobs = self.lock();
            for existing in jobs.iter().filter(|j| j.status == "running") {
                if is_batch(kind) && is_batch(&existing.kind) {
                    return Err(Error::Conflict(format!(
                        "Another {} job is already running",
                        existing.kind
                    )));
                }
                if let Some(cid) = card_id
                    && existing.card_id == Some(cid)
                {
                    return Err(Error::Conflict(format!(
                        "A {} job is already running for card #{cid}",
                        existing.kind
                    )));
                }
            }
            let mut id = uuid::Uuid::new_v4().simple().to_string();
            id.truncate(12);
            let job = Job {
                id,
                kind: kind.to_string(),
                card_id,
                status: "running",
                cancellable,
                cancel_requested: false,
                phase: initial_phase.to_string(),
                done: 0,
                total: 0,
                current_item: None,
                result: Value::Null,
                error: None,
                started_at: now(),
                cancel: Arc::new(AtomicBool::new(false)),
            };
            jobs.push(job.clone());
            job
        };

        let reg = self.clone();
        let jid = job.id.clone();
        let progress = move |phase: &str, done: i64, total: i64, item: Option<&str>| {
            reg.with_job(&jid, |j| {
                j.phase = phase.to_string();
                j.done = done;
                j.total = total;
                j.current_item = item.map(str::to_string);
            });
        };
        let flag = job.cancel.clone();
        let hooks = Hooks {
            progress: Some(Arc::new(progress)),
            cancelled: Some(Arc::new(move || flag.load(Ordering::SeqCst))),
        };
        let fut = f(hooks);
        let reg = self.clone();
        let jid = job.id.clone();
        let batch = is_batch(kind);
        let flag = job.cancel.clone();
        tokio::spawn(async move {
            // run in its own task so a panic becomes a failed job instead of a stuck "running" one
            let outcome = match tokio::spawn(fut).await {
                Ok(r) => r,
                Err(e) => Err(Error::Internal(if e.is_panic() {
                    "job panicked".into()
                } else {
                    "job aborted".into()
                })),
            };
            let cancelled = flag.load(Ordering::SeqCst);
            reg.with_job(&jid, |j| match outcome {
                Err(e) => {
                    if cancelled && !batch {
                        j.status = "cancelled";
                        j.result = Value::Null;
                    } else {
                        j.status = "failed";
                        j.error = Some(e.job_message());
                    }
                }
                Ok(res) => {
                    if cancelled {
                        j.status = "cancelled";
                        // batch jobs keep their partial report; single-card jobs discard their result
                        j.result = if batch { res } else { Value::Null };
                    } else {
                        j.status = "done";
                        j.result = res;
                    }
                }
            });
        });
        Ok(job.to_dict())
    }

    pub fn get(&self, id: &str) -> Option<Value> {
        self.lock().iter().find(|j| j.id == id).map(Job::to_dict)
    }

    pub fn list_active(&self) -> Vec<Value> {
        self.lock()
            .iter()
            .filter(|j| j.status == "running")
            .map(Job::to_dict)
            .collect()
    }

    /// `NotFound("job not found")` or `Conflict("<kind> jobs cannot be cancelled")`.
    pub fn cancel(&self, id: &str) -> Result<Value> {
        let mut jobs = self.lock();
        let Some(j) = jobs.iter_mut().find(|j| j.id == id) else {
            return Err(Error::NotFound("job not found".into()));
        };
        if !j.cancellable {
            return Err(Error::Conflict(format!(
                "{} jobs cannot be cancelled",
                j.kind
            )));
        }
        if j.status == "running" {
            j.cancel_requested = true;
            j.cancel.store(true, Ordering::SeqCst);
        }
        Ok(j.to_dict())
    }

    /// Test helper: wait until a job is no longer running.
    pub async fn wait(&self, id: &str, timeout: Duration) -> Result<Value> {
        let deadline = tokio::time::Instant::now() + timeout;
        while tokio::time::Instant::now() < deadline {
            if let Some(j) = self.get(id)
                && j["status"] != "running"
            {
                return Ok(j);
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        Err(Error::Internal(format!(
            "job {id} did not finish within {timeout:?}"
        )))
    }
}
