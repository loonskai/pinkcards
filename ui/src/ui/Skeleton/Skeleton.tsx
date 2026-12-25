import { useEffect, useState } from 'react';
import styles from './Skeleton.module.css';

export type SkeletonShape = 'text' | 'row' | 'card' | 'tile';

export type SkeletonProps = {
  shape: SkeletonShape;
  count?: number;
  label?: string;
  /** Whether data is currently loading. */
  loading?: boolean;
  /** Wait before showing skeleton, in ms. */
  delay?: number;
  /** Minimum time to stay visible once shown, in ms. */
  minShow?: number;
  /** Freeze shimmer animation (for static snapshots). */
  still?: boolean;
  className?: string;
};

export function Skeleton({
  shape,
  count = 1,
  label = 'Loading cards',
  loading = true,
  delay = 300,
  minShow = 500,
  still = false,
  className,
}: SkeletonProps) {
  const [visible, setVisible] = useState(loading && delay === 0);
  const [minElapsed, setMinElapsed] = useState(false);

  useEffect(() => {
    if (!loading) return;
    if (delay <= 0) {
      setVisible(true);
      setMinElapsed(false);
      return;
    }
    const timer = setTimeout(() => {
      setVisible(true);
      setMinElapsed(false);
    }, delay);
    return () => clearTimeout(timer);
  }, [loading, delay]);

  useEffect(() => {
    if (!visible) return;
    if (minShow <= 0) {
      setMinElapsed(true);
      return;
    }
    const timer = setTimeout(() => setMinElapsed(true), minShow);
    return () => clearTimeout(timer);
  }, [visible, minShow]);

  useEffect(() => {
    if (!loading && visible && minElapsed) {
      setVisible(false);
    }
  }, [loading, visible, minElapsed]);

  if (!visible) return null;

  const barClass = still ? `${styles.skel} ${styles.still}` : styles.skel;
  const items = Array.from({ length: count }, (_, i) => i);

  return (
    <div className={[styles.group, className ?? ''].filter(Boolean).join(' ')}>
      <span role="status" aria-live="polite" className={styles.srOnly}>
        {label}
      </span>
      {items.map((idx) => {
        if (shape === 'text') {
          return (
            <div key={idx} className={styles.textBlock} aria-hidden="true">
              <div className={`${barClass} ${styles.heading}`} />
              <div className={barClass} />
              <div className={`${barClass} ${styles.short}`} />
            </div>
          );
        }
        if (shape === 'row') {
          return (
            <div key={idx} className={styles.row} aria-hidden="true">
              <div className={`${barClass} ${styles.avatar}`} />
              <div className={styles.rowLines}>
                <div className={`${barClass} ${styles.half}`} />
                <div className={`${barClass} ${styles.third}`} />
              </div>
            </div>
          );
        }
        if (shape === 'tile') {
          return (
            <div key={idx} className={styles.tile} aria-hidden="true">
              <div className={`${barClass} ${styles.tileNum}`} />
              <div className={`${barClass} ${styles.half}`} />
            </div>
          );
        }
        return (
          <div key={idx} className={styles.card} aria-hidden="true">
            <div className={`${barClass} ${styles.heading}`} />
            <div className={barClass} />
            <div className={`${barClass} ${styles.short}`} />
          </div>
        );
      })}
    </div>
  );
}
