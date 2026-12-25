import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from 'react';
import { Button } from '../Button/Button';
import { TextField } from '../TextField/TextField';
import styles from './Dialog.module.css';

type KindProps =
  | { kind?: 'normal'; typeToConfirm?: never }
  | { kind: 'danger'; typeToConfirm?: string };

export type DialogProps = KindProps & {
  open: boolean;
  title: string;
  children: ReactNode;
  confirmLabel: string;
  cancelLabel?: string;
  /** Cooldown in ms to ignore a second confirm click on danger dialogs. */
  dangerCooldown?: number;
  /** Initial typed value for visual stories. */
  initialTyped?: string;
  onConfirm: () => void;
  onCancel: () => void;
  className?: string;
};

export function Dialog({
  open,
  title,
  children,
  confirmLabel,
  cancelLabel = 'Cancel',
  kind = 'normal',
  typeToConfirm,
  dangerCooldown = 300,
  initialTyped = '',
  onConfirm,
  onCancel,
  className,
}: DialogProps) {
  const titleId = useId();
  const dialogRef = useRef<HTMLDialogElement | null>(null);
  const openerRef = useRef<HTMLElement | null>(null);
  const cooldownRef = useRef(false);
  const [typed, setTyped] = useState(initialTyped);

  useEffect(() => {
    setTyped(initialTyped);
  }, [initialTyped, open]);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;

    if (open) {
      if (!dialog.open) {
        openerRef.current = document.activeElement as HTMLElement | null;
        dialog.showModal();
      }
      requestAnimationFrame(() => {
        if (typeToConfirm) {
          const input = dialog.querySelector<HTMLInputElement>('input');
          input?.focus();
        } else {
          const safeBtn = dialog.querySelector<HTMLButtonElement>('[data-safe-wrap] button');
          safeBtn?.focus();
        }
      });
    } else if (dialog.open) {
      dialog.close();
      openerRef.current?.focus();
    }
  }, [open, typeToConfirm]);

  const confirmBlocked =
    typeToConfirm && typed.trim() !== typeToConfirm
      ? `Type ${typeToConfirm} to confirm`
      : undefined;

  function handleConfirm() {
    if (confirmBlocked) return;
    if (kind === 'danger') {
      if (cooldownRef.current) return;
      cooldownRef.current = true;
      setTimeout(() => {
        cooldownRef.current = false;
      }, dangerCooldown);
    }
    onConfirm();
  }

  function handleKeyDown(e: KeyboardEvent<HTMLDialogElement>) {
    if (e.key === 'Escape') {
      e.preventDefault();
      onCancel();
      return;
    }
    if (e.key === 'Tab' && dialogRef.current) {
      const focusable = Array.from(
        dialogRef.current.querySelectorAll<HTMLElement>(
          'button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), a[href], [tabindex]:not([tabindex="-1"])',
        ),
      );
      if (focusable.length === 0) return;
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (e.shiftKey) {
        if (document.activeElement === first || !dialogRef.current.contains(document.activeElement)) {
          e.preventDefault();
          last.focus();
        }
      } else {
        if (document.activeElement === last || !dialogRef.current.contains(document.activeElement)) {
          e.preventDefault();
          first.focus();
        }
      }
    }
  }

  return (
    <dialog
      ref={dialogRef}
      role={kind === 'danger' ? 'alertdialog' : undefined}
      aria-labelledby={titleId}
      className={[styles.dialog, className ?? ''].filter(Boolean).join(' ')}
      onKeyDown={handleKeyDown}
      onCancel={(e) => {
        e.preventDefault();
        onCancel();
      }}
    >
      {open && (
        <div className={styles.inner}>
          <h2 id={titleId} className={styles.title}>
            {title}
          </h2>
          <div className={styles.body}>{children}</div>
          {typeToConfirm && (
            <TextField
              label={`Type ${typeToConfirm} to confirm`}
              value={typed}
              onChange={setTyped}
            />
          )}
          <div className={styles.actions}>
            <span data-safe-wrap="">
              <Button variant="secondary" onClick={onCancel} className={styles.safeMarker}>
                {cancelLabel}
              </Button>
            </span>
            <Button
              variant={kind === 'danger' ? 'danger' : 'primary'}
              blockedReason={confirmBlocked}
              onClick={handleConfirm}
            >
              {confirmLabel}
            </Button>
          </div>
        </div>
      )}
    </dialog>
  );
}
