import { useEffect, useState, type KeyboardEvent } from 'react';
import { Button } from '../Button/Button';
import { Icon, type IconName } from '../Icon/Icon';
import { IconButton } from '../IconButton/IconButton';
import styles from './Toast.module.css';

export type ToastKind = 'success' | 'info' | 'warning' | 'error';

export type ToastAction = {
  label: string;
  onClick: () => void;
};

type DurationProps =
  | { kind: 'error'; duration?: 'stay' }
  | { kind: Exclude<ToastKind, 'error'>; duration?: number | 'stay' };

export type ToastProps = DurationProps & {
  title: string;
  text?: string;
  action?: ToastAction;
  onClose?: () => void;
  className?: string;
};

const ICONS: Record<ToastKind, IconName> = {
  success: 'check',
  info: 'sync',
  warning: 'warning',
  error: 'warning',
};

export function Toast({
  kind,
  title,
  text,
  action,
  duration = 6000,
  onClose,
  className,
}: ToastProps) {
  const [closed, setClosed] = useState(false);
  const [paused, setPaused] = useState(false);

  const shouldAutoClose =
    kind !== 'error' &&
    duration !== 'stay' &&
    typeof duration === 'number' &&
    duration > 0;

  useEffect(() => {
    if (closed || !shouldAutoClose || paused) return;
    const timer = setTimeout(() => {
      setClosed(true);
      onClose?.();
    }, duration);

    return () => clearTimeout(timer);
  }, [closed, shouldAutoClose, paused, duration, onClose]);

  if (closed) return null;

  function handleClose() {
    setClosed(true);
    onClose?.();
  }

  function handleKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key === 'Escape') {
      event.stopPropagation();
      handleClose();
    }
  }

  return (
    <div
      role={kind === 'error' ? 'alert' : 'status'}
      className={[styles.toast, className ?? ''].filter(Boolean).join(' ')}
      onMouseEnter={() => setPaused(true)}
      onMouseLeave={() => setPaused(false)}
      onFocus={() => setPaused(true)}
      onBlur={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget as Node | null)) {
          setPaused(false);
        }
      }}
      onKeyDown={handleKeyDown}
    >
      <span className={`${styles.mark} ${styles[kind]}`} aria-hidden="true">
        <Icon name={ICONS[kind]} size={16} strokeWidth={2.6} />
      </span>
      <div className={styles.body}>
        <div className={styles.title}>{title}</div>
        {text && <div className={styles.text}>{text}</div>}
        {action && (
          <div className={styles.action}>
            <Button
              variant={kind === 'error' ? 'secondary' : 'ghost'}
              size="sm"
              className={kind !== 'error' ? styles.ghostAlign : undefined}
              onClick={action.onClick}
            >
              {action.label}
            </Button>
          </div>
        )}
      </div>
      <IconButton icon="close" label="Close" onClick={handleClose} />
    </div>
  );
}

export type ToastItem = ToastProps & { id: string };

export function ToastStack({
  items,
  onDismiss,
}: {
  items: readonly ToastItem[];
  onDismiss?: (id: string) => void;
}) {
  const visible = items.slice(-3);
  return (
    <div className={styles.stack}>
      {visible.map(({ id, onClose, ...rest }) => (
        <Toast
          key={id}
          {...rest}
          onClose={() => {
            onClose?.();
            onDismiss?.(id);
          }}
        />
      ))}
    </div>
  );
}
