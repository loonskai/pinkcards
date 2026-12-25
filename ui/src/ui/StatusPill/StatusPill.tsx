import { useEffect, useRef, useState } from 'react';
import { Icon, type IconName } from '../Icon/Icon';
import styles from './StatusPill.module.css';

export type StatusKind = 'synced' | 'syncing' | 'lost' | 'look' | 'paused' | 'none';
export type StatusPillSize = 'sm' | 'lg';

type DetailProps =
  | { status: 'syncing'; detail?: string }
  | { status: Exclude<StatusKind, 'syncing'>; detail?: never };

export type StatusPillProps = DetailProps & {
  size?: StatusPillSize;
  /** Short label variant for tight spaces like Sidebar ("Lost" instead of "Connection lost"). */
  compact?: boolean;
  /** Optional subject name used when announcing a status change politely (e.g. "Zotero"). */
  subject?: string;
  className?: string;
};

const CONFIG: Record<StatusKind, { label: string; shortLabel?: string; icon?: IconName; tone: string }> = {
  synced: { label: 'Synced', icon: 'check', tone: 'success' },
  syncing: { label: 'Syncing', icon: 'sync', tone: 'info' },
  lost: { label: 'Connection lost', shortLabel: 'Lost', icon: 'close', tone: 'error' },
  look: { label: 'Needs a look', shortLabel: 'Look', icon: 'warning', tone: 'warning' },
  paused: { label: 'Paused', icon: 'pause', tone: 'paused' },
  none: { label: 'Not connected', shortLabel: 'Off', tone: 'none' },
};

export function StatusPill({ status, size = 'sm', compact = false, detail, subject, className }: StatusPillProps) {
  const { label, shortLabel, icon, tone } = CONFIG[status];
  const displayLabel = compact && shortLabel ? shortLabel : label;
  const prevStatus = useRef<StatusKind>(status);
  const [announcement, setAnnouncement] = useState('');

  useEffect(() => {
    if (prevStatus.current !== status) {
      prevStatus.current = status;
      const text = subject ? `${subject} ${label.toLowerCase()}` : label;
      setAnnouncement(text);
    }
  }, [status, label, subject]);

  const classes = [
    styles.pill,
    styles[tone],
    size === 'lg' ? styles.lg : '',
    className ?? '',
  ]
    .filter(Boolean)
    .join(' ');

  return (
    <>
      <span className={classes}>
        {icon && (
          <span className={styles.dot} aria-hidden="true">
            <Icon name={icon} size={size === 'lg' ? 13 : 11} strokeWidth={3} />
          </span>
        )}
        <span>
          {displayLabel}
          {status === 'syncing' && detail ? ` ${detail}` : ''}
        </span>
      </span>
      <span role="status" aria-live="polite" className={styles.srOnly}>
        {announcement}
      </span>
    </>
  );
}
