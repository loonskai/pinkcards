import { Tooltip as BaseTooltip } from '@base-ui/react/tooltip';
import { useId, useState, type ReactElement } from 'react';
import { Tag } from '../Tag/Tag';
import styles from './Tooltip.module.css';

export type TooltipSide = 'top' | 'bottom' | 'start' | 'end';

export type TooltipProps = {
  content: string;
  /** Optional bold lead-in for coach tips. */
  title?: string;
  shortcut?: string;
  kind?: 'name' | 'coach';
  side?: TooltipSide;
  /** Hover delay in ms (focus always opens immediately). */
  delay?: number;
  open?: boolean;
  onDismiss?: () => void;
  children: ReactElement;
  className?: string;
};

function mapSide(side: TooltipSide): 'top' | 'bottom' | 'inline-start' | 'inline-end' {
  if (side === 'start') return 'inline-start';
  if (side === 'end') return 'inline-end';
  return side;
}

export function Tooltip({
  content,
  title,
  shortcut,
  kind = 'name',
  side = 'top',
  delay = 500,
  open,
  onDismiss,
  children,
  className,
}: TooltipProps) {
  const tipId = useId();
  const [dismissed, setDismissed] = useState(false);
  const [internalOpen, setInternalOpen] = useState(Boolean(open));

  const isNameOpen = open !== undefined ? open : internalOpen;

  if (kind === 'coach') {
    const isVisible = open !== undefined ? open && !dismissed : !dismissed;
    return (
      <span className={[styles.coachWrap, className ?? ''].filter(Boolean).join(' ')}>
        {children}
        {isVisible && (
          <div
            id={tipId}
            role="status"
            className={`${styles.tip} ${styles.coach} ${styles[`coach-${side}`]}`}
          >
            <span className={styles.coachText}>
              {title && <strong className={styles.coachTitle}>{title} </strong>}
              {content}
            </span>
            <button
              type="button"
              className={styles.gotIt}
              onClick={() => {
                setDismissed(true);
                onDismiss?.();
              }}
            >
              Got it
            </button>
          </div>
        )}
      </span>
    );
  }

  return (
    <BaseTooltip.Provider delay={delay}>
      <BaseTooltip.Root open={open} onOpenChange={setInternalOpen}>
        <BaseTooltip.Trigger
          render={children}
          aria-describedby={isNameOpen ? tipId : undefined}
        />
        <BaseTooltip.Portal>
          <BaseTooltip.Positioner side={mapSide(side)} sideOffset={8} className={styles.positioner}>
            <BaseTooltip.Popup
              id={tipId}
              role="tooltip"
              className={[styles.tip, className ?? ''].filter(Boolean).join(' ')}
            >
              <span className={styles.row}>
                <span>{content}</span>
                {shortcut && <Tag kind="key">{shortcut}</Tag>}
              </span>
              <BaseTooltip.Arrow className={styles.arrow} />
            </BaseTooltip.Popup>
          </BaseTooltip.Positioner>
        </BaseTooltip.Portal>
      </BaseTooltip.Root>
    </BaseTooltip.Provider>
  );
}
