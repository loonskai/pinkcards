import { useId, type KeyboardEvent } from 'react';
import { Icon } from '../Icon/Icon';
import styles from './FilterChip.module.css';

type FilterChipKindProps =
  | { kind?: 'filter'; count?: number; on?: boolean }
  | { kind: 'remove'; count?: never; on?: never };

export type FilterChipProps = FilterChipKindProps & {
  label: string;
  /** Larger 44px touch target for phone layouts. */
  touch?: boolean;
  className?: string;
  onChange: (on: boolean) => void;
};

export function FilterChip({
  label,
  count,
  on = false,
  kind = 'filter',
  touch = false,
  className,
  onChange,
}: FilterChipProps) {
  const reasonId = useId();

  if (import.meta.env.DEV && kind === 'filter' && on && count === 0) {
    console.warn('FilterChip: "on" is not allowed together with count 0.');
  }

  const isZero = kind === 'filter' && count === 0;
  const isOn = kind === 'filter' && on && !isZero;
  const zeroReason = isZero ? `No ${label.toLowerCase()} cards` : undefined;

  function handleClick() {
    if (isZero) return;
    if (kind === 'remove') {
      onChange(false);
      return;
    }
    onChange(!isOn);
  }

  function handleKeyDown(event: KeyboardEvent<HTMLButtonElement>) {
    if (kind === 'remove' && (event.key === 'Delete' || event.key === 'Backspace')) {
      event.preventDefault();
      onChange(false);
    }
  }

  const classes = [
    styles.chip,
    kind === 'remove' ? styles.remove : '',
    touch ? styles.touch : '',
    className ?? '',
  ]
    .filter(Boolean)
    .join(' ');

  return (
    <>
      <button
        type="button"
        className={classes}
        aria-pressed={kind === 'filter' ? isOn : undefined}
        aria-disabled={isZero ? true : undefined}
        aria-describedby={isZero ? reasonId : undefined}
        aria-label={kind === 'remove' ? `Remove filter ${label}` : undefined}
        title={zeroReason}
        onClick={handleClick}
        onKeyDown={handleKeyDown}
      >
        {isOn && <Icon name="check" size={14} strokeWidth={2.6} />}
        <span>{label}</span>
        {kind === 'filter' && count !== undefined && (
          <span className={styles.count}>{count}</span>
        )}
        {kind === 'remove' && <Icon name="close" size={14} strokeWidth={1.8} />}
      </button>
      {zeroReason && (
        <span id={reasonId} hidden>
          {zeroReason}
        </span>
      )}
    </>
  );
}
