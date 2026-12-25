import { useEffect, useRef } from 'react';
import { Button } from '../Button/Button';
import { Tag } from '../Tag/Tag';
import styles from './RatingBar.module.css';

export type Rating = 'again' | 'hard' | 'good' | 'easy';

export type RatingIntervals = Record<Rating, string>;

export type RatingBarProps = {
  intervals: RatingIntervals;
  suggested?: Rating;
  /** Changes when a new card is shown, re-enabling rating. */
  cardKey?: string | number;
  phone?: boolean;
  lastRated?: Rating;
  onRate: (rating: Rating) => void;
  onUndo?: () => void;
  className?: string;
};

const RATINGS: readonly { id: Rating; label: string; key: string }[] = [
  { id: 'again', label: 'Again', key: '1' },
  { id: 'hard', label: 'Hard', key: '2' },
  { id: 'good', label: 'Good', key: '3' },
  { id: 'easy', label: 'Easy', key: '4' },
];

const RATING_LABEL: Record<Rating, string> = {
  again: 'Again',
  hard: 'Hard',
  good: 'Good',
  easy: 'Easy',
};

export function RatingBar({
  intervals,
  suggested,
  cardKey,
  phone = false,
  lastRated,
  onRate,
  onUndo,
  className,
}: RatingBarProps) {
  const ratedRef = useRef(false);
  const buttonRefs = useRef<Partial<Record<Rating, HTMLButtonElement | null>>>({});

  useEffect(() => {
    ratedRef.current = false;
  }, [cardKey]);

  useEffect(() => {
    if (suggested) {
      buttonRefs.current[suggested]?.focus();
    }
  }, [suggested, cardKey]);

  function rateOnce(rating: Rating) {
    if (ratedRef.current) return;
    ratedRef.current = true;
    onRate(rating);
  }

  useEffect(() => {
    function handleKeyDown(event: KeyboardEvent) {
      const target = event.target as HTMLElement | null;
      const isTyping =
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.isContentEditable);
      if (isTyping) return;

      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'z' && onUndo) {
        event.preventDefault();
        ratedRef.current = false;
        onUndo();
        return;
      }

      const match = RATINGS.find((r) => r.key === event.key);
      if (match) {
        event.preventDefault();
        rateOnce(match.id);
        return;
      }

      if (event.key === 'Enter' && suggested && target?.tagName !== 'BUTTON') {
        event.preventDefault();
        rateOnce(suggested);
      }
    }

    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  });

  return (
    <div className={[styles.wrap, className ?? ''].filter(Boolean).join(' ')}>
      <div
        className={`${styles.rate} ${phone ? styles.phone : ''}`}
        role="group"
        aria-label="How well did you know it?"
      >
        {RATINGS.map((r) => (
          <button
            key={r.id}
            ref={(el) => {
              buttonRefs.current[r.id] = el;
            }}
            type="button"
            className={styles.btn}
            onClick={() => rateOnce(r.id)}
          >
            <span className={styles.top}>
              <span>{r.label}</span>
              {!phone && <Tag kind="key">{r.key}</Tag>}
            </span>
            <span className={styles.interval}>{intervals[r.id]}</span>
          </button>
        ))}
      </div>

      {onUndo && lastRated && (
        <div className={styles.undoRow}>
          <span className={styles.undoText}>Rated {RATING_LABEL[lastRated]}.</span>
          <Button
            variant="ghost"
            size="sm"
            onClick={() => {
              ratedRef.current = false;
              onUndo();
            }}
          >
            Undo
          </Button>
        </div>
      )}
    </div>
  );
}
