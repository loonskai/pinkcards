import styles from './ProgressBar.module.css';

export type ProgressBarKind = 'job' | 'allowance';

export type ProgressBarProps = {
  value: number;
  max: number;
  label: string;
  kind?: ProgressBarKind;
  valueText?: string;
  /** Hide the top label/value header when embedded inside another component like JobRow. */
  bare?: boolean;
  className?: string;
};

export function ProgressBar({
  value,
  max,
  label,
  kind = 'job',
  valueText,
  bare = false,
  className,
}: ProgressBarProps) {
  if (import.meta.env.DEV && value > max) {
    console.warn(`ProgressBar: value (${value}) is above max (${max}).`);
  }

  const clamped = Math.min(max, Math.max(0, value));
  const pct = max > 0 ? Math.round((clamped / max) * 100) : 0;
  const displayText = valueText ?? `${clamped} of ${max}`;

  const tone =
    kind === 'allowance'
      ? pct >= 100
        ? styles.full
        : pct >= 90
          ? styles.near
          : ''
      : '';

  return (
    <div className={[styles.stack, className ?? ''].filter(Boolean).join(' ')}>
      {!bare && (
        <div className={styles.header}>
          <span className={styles.label}>{label}</span>
          <span className={styles.valueText}>{displayText}</span>
        </div>
      )}
      <div
        className={`${styles.bar} ${tone}`}
        role="progressbar"
        aria-label={label}
        aria-valuenow={clamped}
        aria-valuemin={0}
        aria-valuemax={max}
        aria-valuetext={displayText}
      >
        <span className={styles.fill} style={{ width: `${pct}%` }} />
      </div>
    </div>
  );
}
