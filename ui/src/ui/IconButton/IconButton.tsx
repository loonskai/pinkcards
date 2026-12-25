import { useId, useState, type KeyboardEvent, type MouseEvent } from 'react';
import { Icon, type IconName } from '../Icon/Icon';
import styles from './IconButton.module.css';

type PressedOrCount =
  | { pressed: boolean; count?: never }
  | { count?: number; pressed?: never };

export type IconButtonProps = PressedOrCount & {
  icon: IconName;
  /** Read aloud and shown as tooltip. */
  label: string;
  size?: 'md' | 'lg';
  filled?: boolean;
  blockedReason?: string;
  className?: string;
  onClick: (event: MouseEvent<HTMLButtonElement>) => void;
};

export function IconButton({
  icon,
  label,
  size = 'md',
  filled = false,
  pressed,
  count,
  blockedReason,
  className,
  onClick,
}: IconButtonProps) {
  const tooltipId = useId();
  const reasonId = useId();
  const [hovered, setHovered] = useState(false);
  const [focused, setFocused] = useState(false);
  const [dismissed, setDismissed] = useState(false);

  const showBadge = typeof count === 'number' && count > 0;
  const badgeText = showBadge ? (count >= 10 ? '9+' : String(count)) : null;
  const accessibleLabel = showBadge ? `${label}, ${count} new` : label;
  const tooltipOpen = (hovered || focused) && !dismissed;
  const isBlocked = Boolean(blockedReason);

  const describedBy = [
    tooltipOpen ? tooltipId : '',
    isBlocked ? reasonId : '',
  ]
    .filter(Boolean)
    .join(' ') || undefined;

  function handleKeyDown(event: KeyboardEvent<HTMLButtonElement>) {
    if (event.key === 'Escape' && tooltipOpen) {
      setDismissed(true);
    }
  }

  const classes = [
    styles.button,
    size === 'lg' ? styles.lg : '',
    filled ? styles.filled : '',
    className ?? '',
  ]
    .filter(Boolean)
    .join(' ');

  return (
    <span className={styles.wrap}>
      <button
        type="button"
        className={classes}
        aria-label={accessibleLabel}
        aria-pressed={pressed}
        aria-disabled={isBlocked ? true : undefined}
        aria-describedby={describedBy}
        onClick={isBlocked ? undefined : onClick}
        onMouseEnter={() => {
          setHovered(true);
          setDismissed(false);
        }}
        onMouseLeave={() => setHovered(false)}
        onFocus={() => {
          setFocused(true);
          setDismissed(false);
        }}
        onBlur={() => {
          setFocused(false);
          setDismissed(false);
        }}
        onKeyDown={handleKeyDown}
      >
        <Icon name={icon} size={20} />
      </button>
      {badgeText && (
        <span className={styles.badge} aria-hidden="true">
          {badgeText}
        </span>
      )}
      {tooltipOpen && (
        <span id={tooltipId} role="tooltip" className={styles.tip}>
          {label}
        </span>
      )}
      {blockedReason && (
        <span id={reasonId} hidden>
          {blockedReason}
        </span>
      )}
    </span>
  );
}
