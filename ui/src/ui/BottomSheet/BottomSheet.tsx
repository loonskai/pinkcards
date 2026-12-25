import { useEffect, useId, useRef, type ReactNode } from 'react';
import { Button } from '../Button/Button';
import { IconButton } from '../IconButton/IconButton';
import styles from './BottomSheet.module.css';

export type BottomSheetProps = {
  open: boolean;
  title: string;
  action?: { label: string; onClick: () => void };
  onReset?: () => void;
  onClose: () => void;
  children: ReactNode;
  className?: string;
};

export function BottomSheet({
  open,
  title,
  action,
  onReset,
  onClose,
  children,
  className,
}: BottomSheetProps) {
  const titleId = useId();
  const dialogRef = useRef<HTMLDialogElement | null>(null);
  const openerRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;

    if (open) {
      if (!dialog.open) {
        openerRef.current = document.activeElement as HTMLElement | null;
        dialog.showModal();
      }
    } else if (dialog.open) {
      dialog.close();
      openerRef.current?.focus();
    }
  }, [open]);

  return (
    <dialog
      ref={dialogRef}
      aria-labelledby={titleId}
      className={[styles.sheet, className ?? ''].filter(Boolean).join(' ')}
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
      onKeyDown={(e) => {
        if (e.key === 'Escape') {
          e.preventDefault();
          onClose();
        }
      }}
      onClick={(e) => {
        if (e.target === dialogRef.current) {
          onClose();
        }
      }}
    >
      {open && (
        <div className={styles.inner}>
          <span className={styles.handle} aria-hidden="true" />
          <div className={styles.header}>
            <h2 id={titleId} className={styles.title}>
              {title}
            </h2>
            {onReset && (
              <Button variant="ghost" size="sm" onClick={onReset}>
                Reset
              </Button>
            )}
            <IconButton icon="close" label="Close" onClick={onClose} />
          </div>
          <div className={styles.body}>{children}</div>
          {action && (
            <div className={styles.footer}>
              <Button variant="primary" size="lg" block onClick={action.onClick}>
                {action.label}
              </Button>
            </div>
          )}
        </div>
      )}
    </dialog>
  );
}
