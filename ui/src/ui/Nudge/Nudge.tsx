import { useEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import shadowCss from './Nudge.shadow.css?inline';
import styles from './Nudge.module.css';

export type NudgeTarget = {
  word: string;
  level: string;
};

export type NudgeProps = {
  /** What was typed. Always shown with corner marks so open never lacks corners. */
  from: string;
  /** A word being learned. */
  to: NudgeTarget;
  /** Corners only when closed; 252px shadow-DOM card when open. */
  open?: boolean;
  onUse: () => void;
  onLater: () => void;
  onMore?: () => void;
  className?: string;
};

/**
 * Corner brackets around the typed word, plus an isolated Shadow DOM card when open.
 * Never steals focus on mount and keeps page styles from reaching the card.
 */
export function Nudge({
  from,
  to,
  open = false,
  onUse,
  onLater,
  onMore,
  className,
}: NudgeProps) {
  const hostRef = useRef<HTMLSpanElement | null>(null);
  const [shadowRoot, setShadowRoot] = useState<ShadowRoot | null>(null);

  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;
    const root = host.shadowRoot ?? host.attachShadow({ mode: 'open' });
    setShadowRoot(root);
  }, [open]);

  return (
    <span className={styles.wrap}>
      <span className={[styles.corner, className ?? ''].filter(Boolean).join(' ')}>{from}</span>
      {open && (
        <span ref={hostRef} className={styles.host} data-nudge-host="">
          {shadowRoot &&
            createPortal(
              <>
                <style>{shadowCss}</style>
                <div
                  className="card"
                  role="dialog"
                  aria-label="Use a word you are learning"
                  onKeyDown={(e) => {
                    if (e.key === 'Escape') {
                      e.preventDefault();
                      onLater();
                    }
                  }}
                >
                  <div className="words">
                    <span className="from">{from}</span>
                    <div className="toRow">
                      <strong className="toWord">{to.word}</strong>
                      <span className="level">{to.level}</span>
                    </div>
                  </div>
                  <div className="actions">
                    <button type="button" className="useBtn" onClick={onUse}>
                      Use
                    </button>
                    <button type="button" className="laterBtn" onClick={onLater}>
                      Not now
                    </button>
                    <button
                      type="button"
                      className="moreBtn"
                      aria-label="More"
                      onClick={onMore ?? onLater}
                    >
                      <svg
                        width="20"
                        height="20"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        strokeWidth="1.8"
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        aria-hidden="true"
                      >
                        <path d="M5.5 12h.1M12 12h.1M18.5 12h.1" />
                      </svg>
                    </button>
                  </div>
                </div>
              </>,
              shadowRoot,
            )}
        </span>
      )}
    </span>
  );
}
