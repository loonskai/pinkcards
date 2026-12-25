import { Button } from '../Button/Button';
import { Icon } from '../Icon/Icon';
import { ProgressBar } from '../ProgressBar/ProgressBar';
import styles from './JobRow.module.css';

export type JobKind = 'sync' | 'approve' | 'push' | 'export';
export type JobState = 'waiting' | 'running' | 'done' | 'partly' | 'failed' | 'stopped';

type StateProps =
  | { state: 'running'; error?: never; onRetry?: never }
  | { state: 'done'; error?: never; onRetry?: never }
  | { state: 'waiting'; error?: never; onRetry?: never }
  | { state: 'partly' | 'failed' | 'stopped'; error?: string; onRetry?: (failedIds?: readonly string[]) => void };

export type JobRowProps = StateProps & {
  kind: JobKind;
  done?: number;
  total?: number;
  failedIds?: readonly string[];
  meta?: string;
  onStop?: () => void;
  action?: { label: string; onClick: () => void };
  className?: string;
};

const LABELS: Record<JobKind, { running: string; waiting: string; past: string; failed: string }> = {
  sync: { running: 'Syncing words', waiting: 'Waiting to sync', past: 'synced', failed: 'Sync failed' },
  approve: { running: 'Approving cards', waiting: 'Waiting to approve', past: 'approved', failed: 'Approval failed' },
  push: { running: 'Pushing to Anki', waiting: 'Waiting to push', past: 'pushed', failed: 'Push failed' },
  export: { running: 'Exporting .apkg', waiting: 'Waiting to export', past: 'exported', failed: 'Export failed' },
};

export function JobRow({
  kind,
  state,
  done,
  total,
  failedIds,
  meta,
  error,
  onStop,
  onRetry,
  action,
  className,
}: JobRowProps) {
  const words = LABELS[kind];
  const failedCount =
    failedIds?.length ?? (total !== undefined && done !== undefined ? Math.max(0, total - done) : 0);

  let title: string;
  if (state === 'running') {
    title = words.running;
  } else if (state === 'waiting') {
    title = words.waiting;
  } else if (state === 'done') {
    title = done !== undefined ? `${done} cards ${words.past}` : `Cards ${words.past}`;
  } else if (state === 'partly') {
    title = `${done ?? 0} ${words.past}, ${failedCount} failed`;
  } else if (state === 'stopped') {
    title = `Stopped, ${done ?? 0} ${words.past}`;
  } else {
    title = words.failed;
  }

  const subtitle =
    error ??
    (state === 'running' && done !== undefined && total !== undefined
      ? meta
        ? `${done} of ${total}, ${meta}`
        : `${done} of ${total}`
      : meta);

  const retryLabel = failedCount > 0 ? `Try ${failedCount} again` : 'Try again';

  return (
    <div className={[styles.row, className ?? ''].filter(Boolean).join(' ')}>
      <span className={styles.leading} aria-hidden="true">
        {state === 'running' && <span className={styles.spin} />}
        {state === 'waiting' && (
          <span className={`${styles.mark} ${styles.waiting}`}>
            <Icon name="sync" size={16} strokeWidth={2.4} />
          </span>
        )}
        {state === 'done' && (
          <span className={`${styles.mark} ${styles.success}`}>
            <Icon name="check" size={16} strokeWidth={2.6} />
          </span>
        )}
        {state === 'partly' && (
          <span className={`${styles.mark} ${styles.warning}`}>
            <Icon name="warning" size={16} strokeWidth={2.6} />
          </span>
        )}
        {state === 'failed' && (
          <span className={`${styles.mark} ${styles.error}`}>
            <Icon name="warning" size={16} strokeWidth={2.6} />
          </span>
        )}
        {state === 'stopped' && (
          <span className={`${styles.mark} ${styles.stopped}`}>
            <Icon name="pause" size={16} strokeWidth={2.6} />
          </span>
        )}
      </span>

      <div className={styles.body}>
        <div className={styles.title}>{title}</div>
        {subtitle && <div className={styles.subtitle}>{subtitle}</div>}
        {state === 'running' && done !== undefined && total !== undefined && (
          <div className={styles.progress}>
            <ProgressBar label="Progress" value={done} max={total} bare />
          </div>
        )}
      </div>

      <div className={styles.trailing}>
        {state === 'running' && onStop && (
          <Button variant="ghost" size="sm" onClick={onStop}>
            Stop
          </Button>
        )}
        {state === 'done' && action && (
          <Button variant="ghost" size="sm" onClick={action.onClick}>
            {action.label}
          </Button>
        )}
        {(state === 'partly' || state === 'failed' || state === 'stopped') && onRetry && (
          <Button variant="secondary" size="sm" onClick={() => onRetry(failedIds)}>
            {retryLabel}
          </Button>
        )}
      </div>
    </div>
  );
}
