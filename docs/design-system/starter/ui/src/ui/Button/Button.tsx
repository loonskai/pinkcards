import { useId, type MouseEvent, type ReactNode } from 'react';
import styles from './Button.module.css';

export type ButtonProps = {
  children: ReactNode;
  variant?: 'primary' | 'secondary' | 'ghost' | 'danger' | 'danger-quiet';
  size?: 'sm' | 'md' | 'lg';
  /** Says why the button cannot be used now. The button stays in the tab order. */
  blockedReason?: string;
  onClick: (event: MouseEvent<HTMLButtonElement>) => void;
};

export function Button({ children, variant = 'secondary', size = 'md', blockedReason, onClick }: ButtonProps) {
  const reasonId = useId();
  return (
    <>
      <button
        type="button"
        className={[styles.button, styles[variant], styles[size]].join(' ')}
        aria-disabled={blockedReason ? true : undefined}
        aria-describedby={blockedReason ? reasonId : undefined}
        title={blockedReason}
        onClick={blockedReason ? undefined : onClick}
      >
        {children}
      </button>
      {blockedReason && <span id={reasonId} hidden>{blockedReason}</span>}
    </>
  );
}
