import { Card } from '../Card/Card';
import styles from './StatTile.module.css';

export type StatUnit = 'percent' | 'minutes';

export type StatTileProps = {
  label: string;
  value: number | null;
  unit?: StatUnit;
  note?: string;
  locale?: string;
  /** True when there are not enough reviews yet to show a meaningful percentage. */
  notEnough?: boolean;
  className?: string;
};

export function StatTile({
  label,
  value,
  unit,
  note,
  locale = 'en-GB',
  notEnough = false,
  className,
}: StatTileProps) {
  const showEmpty = notEnough || value === null;
  let formatted = '';
  if (!showEmpty) {
    const num = new Intl.NumberFormat(locale).format(value);
    if (unit === 'percent') formatted = `${num} %`;
    else if (unit === 'minutes') formatted = `${num} min`;
    else formatted = num;
  }

  return (
    <Card as="article" className={[styles.tile, className ?? ''].filter(Boolean).join(' ')}>
      <span className={styles.label}>{label}</span>
      {showEmpty ? (
        <span className={styles.empty}>Not enough reviews yet</span>
      ) : (
        <span className={styles.value}>{formatted}</span>
      )}
      {note && <span className={styles.note}>{note}</span>}
    </Card>
  );
}
