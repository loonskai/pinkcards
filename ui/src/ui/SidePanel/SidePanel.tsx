import { useEffect, useId, useRef, useState, type ReactNode } from 'react';
import { Button } from '../Button/Button';
import { IconButton } from '../IconButton/IconButton';
import styles from './SidePanel.module.css';

type PositionProps =
  | { position: { index: number; total: number }; onMove?: (delta: -1 | 1) => void }
  | { position?: never; onMove?: never };

export type SidePanelProps = PositionProps & {
  open: boolean;
  title: string;
  dirty?: boolean;
  /** Show the unsaved confirmation bar immediately (for visual stories). */
  askUnsaved?: boolean;
  width?: number;
  children: ReactNode;
  onSave?: () => void;
  onClose: () => void;
  className?: string;
};

export function SidePanel({
  open,
  title,
  position,
  onMove,
  dirty = false,
  askUnsaved = false,
  width = 440,
  children,
  onSave,
  onClose,
  className,
}: SidePanelProps) {
  const titleId = useId();
  const dialogRef = useRef<HTMLDialogElement | null>(null);
  const titleRef = useRef<HTMLHeadingElement | null>(null);
  const openerRef = useRef<HTMLElement | null>(null);
  const [confirmingClose, setConfirmingClose] = useState(askUnsaved);

  useEffect(() => {
    setConfirmingClose(askUnsaved);
  }, [askUnsaved, open]);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;

    if (open) {
      if (!dialog.open) {
        openerRef.current = document.activeElement as HTMLElement | null;
        dialog.showModal();
      }
      requestAnimationFrame(() => {
        titleRef.current?.focus();
      });
    } else if (dialog.open) {
      dialog.close();
      openerRef.current?.focus();
    }
  }, [open]);

  function requestClose() {
    if (dirty) {
      setConfirmingClose(true);
      return;
    }
    onClose();
  }

  const atStart = position ? position.index <= 1 : true;
  const atEnd = position ? position.index >= position.total : true;

  return (
    <dialog
      ref={dialogRef}
      aria-labelledby={titleId}
      className={[styles.panel, className ?? ''].filter(Boolean).join(' ')}
      style={{ maxWidth: width }}
      onCancel={(e) => {
        e.preventDefault();
        requestClose();
      }}
      onClick={(e) => {
        if (e.target === dialogRef.current) {
          requestClose();
        }
      }}
      onKeyDown={(e) => {
        if (e.key === 'Escape') {
          e.preventDefault();
          requestClose();
          return;
        }
        if (!position || !onMove) return;
        const target = e.target as HTMLElement | null;
        if (
          target &&
          (target.tagName === 'INPUT' ||
            target.tagName === 'TEXTAREA' ||
            target.isContentEditable)
        ) {
          return;
        }
        if (e.key === 'ArrowUp' && !atStart) {
          e.preventDefault();
          onMove(-1);
        } else if (e.key === 'ArrowDown' && !atEnd) {
          e.preventDefault();
          onMove(1);
        }
      }}
    >
      {open && (
        <div className={styles.inner}>
          <div className={styles.header}>
            <span className={styles.pos}>
              {position ? `${position.index} of ${position.total}` : ''}
            </span>
            {position && onMove && (
              <>
                <IconButton
                  icon="chevron-left"
                  label="Previous card"
                  blockedReason={atStart ? 'First card' : undefined}
                  onClick={() => onMove(-1)}
                />
                <IconButton
                  icon="chevron-right"
                  label="Next card"
                  blockedReason={atEnd ? 'Last card' : undefined}
                  onClick={() => onMove(1)}
                />
              </>
            )}
            <IconButton icon="close" label="Close" onClick={requestClose} />
          </div>

          <h2 id={titleId} ref={titleRef} tabIndex={-1} className={styles.title}>
            {title}
          </h2>

          <div className={styles.body}>{children}</div>

          {confirmingClose && (
            <div className={styles.unsaved} role="region" aria-label="Unsaved changes">
              <span className={styles.unsavedTitle}>Save your change?</span>
              <div className={styles.unsavedActions}>
                {onSave && (
                  <Button
                    variant="primary"
                    onClick={() => {
                      setConfirmingClose(false);
                      onSave();
                    }}
                  >
                    Save
                  </Button>
                )}
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={() => setConfirmingClose(false)}
                >
                  Keep editing
                </Button>
                <Button
                  variant="danger-quiet"
                  size="sm"
                  onClick={() => {
                    setConfirmingClose(false);
                    onClose();
                  }}
                >
                  Discard
                </Button>
              </div>
            </div>
          )}
        </div>
      )}
    </dialog>
  );
}
