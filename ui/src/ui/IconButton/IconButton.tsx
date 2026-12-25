import {
  forwardRef,
  useId,
  useState,
  type ButtonHTMLAttributes,
  type KeyboardEvent,
  type MouseEvent,
} from 'react';
import { Icon, type IconName } from '../Icon/Icon';
import styles from './IconButton.module.css';

type PressedOrCount =
  | { pressed: boolean; count?: never }
  | { count?: number; pressed?: never };

type ExtraButtonAttrs = Omit<
  ButtonHTMLAttributes<HTMLButtonElement>,
  'children' | 'type' | 'className' | 'onClick' | 'disabled'
>;

export type IconButtonProps = ExtraButtonAttrs &
  PressedOrCount & {
    icon: IconName;
    /** Read aloud and shown as tooltip. */
    label: string;
    size?: 'md' | 'lg';
    filled?: boolean;
    blockedReason?: string;
    className?: string;
    onClick: (event: MouseEvent<HTMLButtonElement>) => void;
  };

export const IconButton = forwardRef<HTMLButtonElement, IconButtonProps>(function IconButton(
  {
    icon,
    label,
    size = 'md',
    filled = false,
    pressed,
    count,
    blockedReason,
    className,
    onClick,
    onMouseEnter,
    onMouseLeave,
    onFocus,
    onBlur,
    onKeyDown,
    'aria-describedby': ariaDescribedBy,
    ...rest
  },
  ref,
) {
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

  const describedBy =
    [ariaDescribedBy ?? '', tooltipOpen ? tooltipId : '', isBlocked ? reasonId : '']
      .filter(Boolean)
      .join(' ') || undefined;

  function handleKeyDown(event: KeyboardEvent<HTMLButtonElement>) {
    if (event.key === 'Escape' && tooltipOpen) {
      setDismissed(true);
    }
    onKeyDown?.(event);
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
        {...rest}
        ref={ref}
        type="button"
        className={classes}
        aria-label={accessibleLabel}
        aria-pressed={pressed}
        aria-disabled={isBlocked ? true : undefined}
        aria-describedby={describedBy}
        onClick={isBlocked ? undefined : onClick}
        onMouseEnter={(e) => {
          setHovered(true);
          setDismissed(false);
          onMouseEnter?.(e);
        }}
        onMouseLeave={(e) => {
          setHovered(false);
          onMouseLeave?.(e);
        }}
        onFocus={(e) => {
          setFocused(true);
          setDismissed(false);
          onFocus?.(e);
        }}
        onBlur={(e) => {
          setFocused(false);
          setDismissed(false);
          onBlur?.(e);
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
});
