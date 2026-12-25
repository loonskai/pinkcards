import { useEffect, useState } from 'react';
import { Button } from '../Button/Button';
import { ProgressBar } from '../ProgressBar/ProgressBar';
import { StatusPill, type StatusKind } from '../StatusPill/StatusPill';
import styles from './SourceRow.module.css';

export type SourceInfo = {
  name: string;
  logo: string;
  words?: number;
  lastSync?: string;
  detail?: string;
};

export type SourceRowProps = {
  source: SourceInfo;
  status: StatusKind;
  progress?: { done: number; total: number };
  onAction: () => Promise<void> | void;
  onOpen?: () => void;
  className?: string;
};

function actionLabel(status: StatusKind): string {
  switch (status) {
    case 'synced':
      return 'Sync';
    case 'syncing':
      return 'Syncing';
    case 'lost':
    case 'look':
      return 'Fix';
    case 'paused':
      return 'Resume';
    case 'none':
      return 'Set up';
  }
}

export function SourceRow({
  source,
  status,
  progress,
  onAction,
  onOpen,
  className,
}: SourceRowProps) {
  const [localStatus, setLocalStatus] = useState<StatusKind>(status);

  useEffect(() => {
    setLocalStatus(status);
  }, [status]);

  async function handleAction() {
    if (localStatus === 'syncing') return;
    if (localStatus === 'synced') {
      setLocalStatus('syncing');
    }
    try {
      await onAction();
    } catch {
      setLocalStatus('lost');
    }
  }

  const subtitle =
    source.detail ??
    (source.words !== undefined && source.lastSync
      ? `${source.words} words, ${source.lastSync}`
      : source.lastSync ?? '');

  const label = actionLabel(localStatus);

  return (
    <div className={[styles.row, className ?? ''].filter(Boolean).join(' ')}>
      <span className={styles.logo} aria-hidden="true">
        {source.logo}
      </span>
      <div className={styles.body}>
        {onOpen ? (
          <a
            href="#source"
            className={styles.nameLink}
            onClick={(e) => {
              e.preventDefault();
              onOpen();
            }}
          >
            {source.name}
          </a>
        ) : (
          <span className={styles.name}>{source.name}</span>
        )}
        {subtitle && <span className={styles.subtitle}>{subtitle}</span>}
        {localStatus === 'syncing' && progress && (
          <div className={styles.progress}>
            <ProgressBar
              label={`Syncing ${source.name}`}
              value={progress.done}
              max={progress.total}
              bare
            />
          </div>
        )}
      </div>
      <div className={styles.trailing}>
        {localStatus === 'syncing' ? (
          <StatusPill
            status="syncing"
            detail={progress ? `${progress.done} of ${progress.total}` : undefined}
            subject={source.name}
          />
        ) : (
          <StatusPill status={localStatus} subject={source.name} />
        )}
        {localStatus === 'syncing' ? (
          <Button variant="secondary" size="sm" busy={progress ?? true} onClick={() => {}}>
            Syncing
          </Button>
        ) : (
          <Button variant="secondary" size="sm" onClick={handleAction}>
            {label}
          </Button>
        )}
      </div>
    </div>
  );
}
