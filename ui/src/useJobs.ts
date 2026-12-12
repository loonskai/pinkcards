import { useCallback, useEffect, useRef, useState } from "react";
import { api, Job, JobStart } from "./api";

const BATCH_KINDS = new Set(["sync", "approve", "push", "export"]);

type FinishCallback = (job: Job) => void;

export function useJobs(onAnyFinish?: FinishCallback) {
  const [jobs, setJobs] = useState<Record<string, Job>>({});
  const callbacksRef = useRef<Record<string, FinishCallback>>({});
  const onAnyRef = useRef<FinishCallback | undefined>(onAnyFinish);
  onAnyRef.current = onAnyFinish;

  const finishJob = useCallback((j: Job) => {
    setJobs((prev) => {
      const next = { ...prev };
      delete next[j.id];
      return next;
    });
    const cb = callbacksRef.current[j.id];
    delete callbacksRef.current[j.id];
    if (cb) cb(j);
    else onAnyRef.current?.(j);
  }, []);

  // Re-attach to any running jobs on page load
  useEffect(() => {
    api.activeJobs().then((list) => {
      if (!list.length) return;
      setJobs((prev) => {
        const next = { ...prev };
        for (const j of list) next[j.id] = j;
        return next;
      });
    }).catch(() => { /* ignore */ });
  }, []);

  const activeIds = Object.keys(jobs);

  // Poll every 600ms while any job is active
  useEffect(() => {
    if (activeIds.length === 0) return;
    let cancelled = false;
    const poll = async () => {
      for (const id of activeIds) {
        try {
          const j = await api.job(id);
          if (cancelled) return;
          if (j.status !== "running") {
            finishJob(j);
          } else {
            setJobs((prev) => (prev[id] ? { ...prev, [id]: j } : prev));
          }
        } catch {
          // If backend restarted and lost in-memory job, drop it cleanly
          if (!cancelled) {
            setJobs((prev) => {
              const next = { ...prev };
              delete next[id];
              return next;
            });
            delete callbacksRef.current[id];
          }
        }
      }
    };
    const timer = setInterval(poll, 600);
    return () => { cancelled = true; clearInterval(timer); };
  }, [activeIds.join(","), finishJob]);

  const start = useCallback(async (
    startPromise: Promise<JobStart>,
    onFinish?: FinishCallback,
  ): Promise<Job | null> => {
    const { job_id } = await startPromise;
    if (onFinish) callbacksRef.current[job_id] = onFinish;
    const j = await api.job(job_id);
    if (j.status !== "running") {
      finishJob(j);
      return j;
    }
    setJobs((prev) => ({ ...prev, [job_id]: j }));
    return j;
  }, [finishJob]);

  const cancel = useCallback(async (jobId: string) => {
    const j = await api.cancelJob(jobId);
    setJobs((prev) => (prev[jobId] ? { ...prev, [jobId]: j } : prev));
  }, []);

  const activeList = Object.values(jobs);
  const batchJob = activeList.find((j) => BATCH_KINDS.has(j.kind)) ?? null;
  const cardJob = useCallback((cardId: number) => activeList.find((j) => j.card_id === cardId) ?? null, [activeList]);
  const jobByKind = useCallback((kind: string) => activeList.find((j) => j.kind === kind) ?? null, [activeList]);

  return { jobs: activeList, batchJob, cardJob, jobByKind, start, cancel };
}
