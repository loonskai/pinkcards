import { useEffect, useRef } from 'react';
import { Button } from '../Button/Button';
import { Icon, type IconName } from '../Icon/Icon';
import styles from './Notifications.module.css';

export type NotificationKind = 'error' | 'success' | 'warn' | 'info';

export type NotificationItem = {
  id: string;
  kind: NotificationKind;
  title: string;
  time: string;
  read: boolean;
  /** Required: every notification leads to the place where the problem can be fixed. */
  href: string;
};

export type NotificationsProps = {
  items: readonly NotificationItem[];
  onRead: (ids: string[]) => void;
  onNavigate?: (href: string, item: NotificationItem) => void;
  onClose?: () => void;
  className?: string;
};

function kindIcon(kind: NotificationKind): IconName {
  if (kind === 'error') return 'close';
  if (kind === 'success') return 'check';
  if (kind === 'warn') return 'warning';
  return 'bell';
}

export function Notifications({
  items,
  onRead,
  onNavigate,
  onClose,
  className,
}: NotificationsProps) {
  const rootRef = useRef<HTMLDivElement | null>(null);

  if (import.meta.env.DEV) {
    for (const item of items) {
      if (!item.read && !item.href) {
        console.warn(`Notifications: unread item "${item.id}" must have an href.`);
      }
    }
  }

  useEffect(() => {
    function handleKeyDown(e: KeyboardEvent) {
      if (e.key === 'Escape' && onClose) {
        e.preventDefault();
        onClose();
      }
    }
    const el = rootRef.current;
    if (!el) return;
    el.addEventListener('keydown', handleKeyDown);
    return () => el.removeEventListener('keydown', handleKeyDown);
  }, [onClose]);

  const unreadIds = items.filter((i) => !i.read).map((i) => i.id);

  return (
    <div
      ref={rootRef}
      role="region"
      aria-label="Notifications"
      className={[styles.card, className ?? ''].filter(Boolean).join(' ')}
    >
      <div className={styles.header}>
        <h2 className={styles.title}>Notifications</h2>
        {unreadIds.length > 0 && (
          <Button variant="ghost" size="sm" onClick={() => onRead(unreadIds)}>
            Mark all read
          </Button>
        )}
      </div>

      {items.length === 0 ? (
        <div className={styles.empty}>
          <Icon name="bell" size={24} className={styles.emptyIcon} />
          <p className={styles.emptyText}>Nothing new</p>
        </div>
      ) : (
        <ul className={styles.list}>
          {items.map((item) => (
            <li key={item.id} className={styles.li}>
              <a
                href={item.href}
                className={`${styles.row} ${!item.read ? styles.unread : ''}`}
                onClick={(e) => {
                  if (onNavigate) {
                    e.preventDefault();
                    onNavigate(item.href, item);
                  }
                  if (!item.read) {
                    onRead([item.id]);
                  }
                }}
              >
                <span className={`${styles.mark} ${styles[item.kind]}`} aria-hidden="true">
                  <Icon name={kindIcon(item.kind)} size={16} strokeWidth={2.6} />
                </span>
                <span className={styles.body}>
                  <span className={styles.itemTitle}>{item.title}</span>
                  <span className={styles.meta}>
                    {!item.read ? `New. ${item.time}` : item.time}
                  </span>
                </span>
              </a>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
