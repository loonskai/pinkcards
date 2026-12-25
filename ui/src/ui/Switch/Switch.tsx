import { useEffect, useId, useState, type ReactNode } from 'react';
import { Icon } from '../Icon/Icon';
import styles from './Switch.module.css';

export type SwitchProps = {
  checked: boolean;
  label: string;
  description?: string;
  blockedReason?: string;
  /** Hide the visible label (kept as aria-label). */
  hideLabel?: boolean;
  /** Render inside a settings row surface. */
  inRow?: boolean;
  className?: string;
  onChange: (on: boolean) => Promise<void> | void;
};

export function Switch({
  checked,
  label,
  description,
  blockedReason,
  hideLabel = false,
  inRow = false,
  className,
  onChange,
}: SwitchProps) {
  const id = useId();
  const reasonId = useId();
  const [localChecked, setLocalChecked] = useState(checked);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setLocalChecked(checked);
  }, [checked]);

  const isBlocked = Boolean(blockedReason);
  const useRow = inRow || Boolean(description);

  async function handleToggle() {
    if (isBlocked) return;
    const prev = localChecked;
    const next = !prev;
    setLocalChecked(next);
    setError(null);
    try {
      await onChange(next);
    } catch (err) {
      setLocalChecked(prev);
      setError(err instanceof Error ? err.message : 'Could not save setting');
    }
  }

  const control = (
    <button
      id={id}
      type="button"
      role="switch"
      aria-checked={localChecked}
      aria-label={hideLabel ? label : undefined}
      aria-disabled={isBlocked ? true : undefined}
      aria-describedby={isBlocked ? reasonId : undefined}
      title={blockedReason}
      className={styles.switch}
      onClick={handleToggle}
    >
      <span className={styles.knob} aria-hidden="true">
        {localChecked && <Icon name="check" size={12} strokeWidth={3.2} />}
      </span>
    </button>
  );

  const wrapContent = (body: ReactNode) => (
    <div className={[styles.outer, className ?? ''].filter(Boolean).join(' ')}>
      {body}
      {blockedReason && (
        <span id={reasonId} hidden>
          {blockedReason}
        </span>
      )}
      {error && (
        <div role="alert" className={styles.alert}>
          <Icon name="warning" size={16} />
          <span>{error}</span>
        </div>
      )}
    </div>
  );

  if (hideLabel && !useRow) {
    return wrapContent(control);
  }

  if (useRow) {
    return wrapContent(
      <div className={styles.row}>
        <label htmlFor={id} className={styles.rowText}>
          <span className={styles.rowLabel}>{label}</span>
          {description && <span className={styles.description}>{description}</span>}
        </label>
        {control}
      </div>,
    );
  }

  return wrapContent(
    <div className={styles.inline}>
      {control}
      <label htmlFor={id} className={styles.inlineLabel}>
        {label}
      </label>
    </div>,
  );
}
