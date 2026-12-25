import {
  forwardRef,
  useEffect,
  useId,
  useState,
  type ButtonHTMLAttributes,
  type MouseEvent,
  type ReactNode,
} from 'react';
import { Icon, type IconName } from '../Icon/Icon';
import styles from './Button.module.css';

export type ButtonVariant = 'primary' | 'secondary' | 'ghost' | 'danger' | 'danger-quiet';
export type ButtonSize = 'sm' | 'md' | 'lg';
export type ButtonBusy = true | { done: number; total: number };

type VariantSizeProps =
  | { variant?: ButtonVariant; size?: 'md' | 'lg' }
  | { variant?: Exclude<ButtonVariant, 'primary'>; size?: ButtonSize };

type StateProps =
  | {
      busy: ButtonBusy;
      done?: never;
      doneFor?: never;
      blockedReason?: never;
    }
  | {
      busy?: never;
      done?: string;
      doneFor?: number;
      /** Says why the button cannot be used now. The button stays in the tab order. */
      blockedReason?: string;
    };

type ExtraButtonAttrs = Omit<
  ButtonHTMLAttributes<HTMLButtonElement>,
  'children' | 'type' | 'className' | 'onClick' | 'disabled'
>;

export type ButtonProps = ExtraButtonAttrs &
  VariantSizeProps &
  StateProps & {
    children: ReactNode;
    icon?: IconName;
    type?: 'button' | 'submit' | 'reset';
    block?: boolean;
    className?: string;
    onClick: (event: MouseEvent<HTMLButtonElement>) => void;
  };

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(function Button(
  {
    children,
    variant = 'secondary',
    size = 'md',
    icon,
    busy,
    done,
    doneFor = 4000,
    blockedReason,
    type = 'button',
    block = false,
    className,
    onClick,
    'aria-describedby': ariaDescribedBy,
    ...rest
  },
  ref,
) {
  const reasonId = useId();
  const [showingDone, setShowingDone] = useState(Boolean(done));

  useEffect(() => {
    if (!done) {
      setShowingDone(false);
      return;
    }
    setShowingDone(true);
    const timer = setTimeout(() => {
      setShowingDone(false);
    }, doneFor);
    return () => clearTimeout(timer);
  }, [done, doneFor]);

  const isBusy = Boolean(busy);
  const isDone = Boolean(done && showingDone);
  const isBlocked = Boolean(blockedReason);

  const progressPct =
    typeof busy === 'object' && busy.total > 0
      ? Math.min(100, Math.max(0, (busy.done / busy.total) * 100))
      : undefined;

  const classes = [
    styles.button,
    isBusy ? styles.busy : isDone ? styles.done : styles[variant],
    styles[size],
    block ? styles.block : '',
    className ?? '',
  ]
    .filter(Boolean)
    .join(' ');

  const describedBy =
    [ariaDescribedBy ?? '', isBlocked ? reasonId : ''].filter(Boolean).join(' ') || undefined;

  const normalContent = (
    <>
      {icon && <Icon name={icon} size={size === 'sm' ? 16 : 18} />}
      <span>{children}</span>
    </>
  );

  const busyContent = (
    <>
      <span className={styles.spin} aria-hidden="true" />
      <span>
        {children}
        {typeof busy === 'object' ? ` ${busy.done} of ${busy.total}` : ''}
      </span>
    </>
  );

  const doneContent = (
    <>
      <Icon name="check" size={18} />
      <span>{done}</span>
    </>
  );

  return (
    <>
      <button
        {...rest}
        ref={ref}
        type={type}
        className={classes}
        aria-disabled={isBlocked ? true : undefined}
        aria-busy={isBusy ? true : undefined}
        aria-describedby={describedBy}
        title={blockedReason ?? rest.title}
        onClick={isBlocked || isBusy ? undefined : onClick}
      >
        {progressPct !== undefined && (
          <span className={styles.fill} style={{ width: `${progressPct}%` }} aria-hidden="true" />
        )}
        {done ? (
          <span className={styles.swap}>
            <span
              className={styles.layer}
              data-hidden={isDone ? 'true' : undefined}
              aria-hidden={isDone || undefined}
            >
              {normalContent}
            </span>
            <span
              className={styles.layer}
              data-hidden={!isDone ? 'true' : undefined}
              aria-hidden={!isDone || undefined}
            >
              {doneContent}
            </span>
          </span>
        ) : isBusy ? (
          <span className={styles.content}>{busyContent}</span>
        ) : (
          <span className={styles.content}>{normalContent}</span>
        )}
      </button>
      {blockedReason && (
        <span id={reasonId} hidden>
          {blockedReason}
        </span>
      )}
    </>
  );
});
