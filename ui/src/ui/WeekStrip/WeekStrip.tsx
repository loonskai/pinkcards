import { Icon } from '../Icon/Icon';
import styles from './WeekStrip.module.css';

export type DayState = 'reviewed' | 'word' | 'off' | 'none';

export type WeekDay = {
  /** ISO date YYYY-MM-DD */
  date: string;
  state: DayState;
};

export type WeekStripProps = {
  days: readonly WeekDay[];
  /** ISO date YYYY-MM-DD. Pass it in; never read the clock inside. */
  today: string;
  locale?: string;
  /** 0 = Sunday, 1 = Monday, ..., 6 = Saturday. Defaults from locale. */
  weekStart?: number;
  className?: string;
};

const STATE_WORDS: Record<DayState, string> = {
  reviewed: 'reviewed',
  word: 'word added',
  off: 'day off',
  none: 'no activity',
};

function getDefaultWeekStart(locale: string): number {
  try {
    const loc = new Intl.Locale(locale) as Intl.Locale & {
      getWeekInfo?: () => { firstDay: number };
      weekInfo?: { firstDay: number };
    };
    const first = loc.getWeekInfo?.().firstDay ?? loc.weekInfo?.firstDay;
    if (typeof first === 'number') {
      return first % 7; // Intl uses 7 for Sunday, 1 for Monday
    }
  } catch {
    // Fallback below
  }
  const region = locale.split('-')[1]?.toUpperCase();
  if (region === 'US' || region === 'CA' || region === 'JP' || region === 'IL') {
    return 0;
  }
  return 1;
}

function parseIsoDate(iso: string): Date {
  const [y, m, d] = iso.split('-').map(Number);
  return new Date(Date.UTC(y, (m || 1) - 1, d || 1));
}

export function WeekStrip({
  days,
  today,
  locale = 'en-GB',
  weekStart,
  className,
}: WeekStripProps) {
  const startDay = weekStart ?? getDefaultWeekStart(locale);
  const shortFmt = new Intl.DateTimeFormat(locale, { weekday: 'short', timeZone: 'UTC' });
  const longFmt = new Intl.DateTimeFormat(locale, { weekday: 'long', timeZone: 'UTC' });

  const ordered = [...days].sort((a, b) => {
    const da = (parseIsoDate(a.date).getUTCDay() - startDay + 7) % 7;
    const db = (parseIsoDate(b.date).getUTCDay() - startDay + 7) % 7;
    return da - db;
  });

  return (
    <div className={[styles.wrap, className ?? ''].filter(Boolean).join(' ')}>
      <div className={styles.strip} role="list" aria-label="This week">
        {ordered.map((day) => {
          const dt = parseIsoDate(day.date);
          const shortName = shortFmt.format(dt);
          const longName = longFmt.format(dt);
          const isToday = day.date === today;
          const ariaLabel = `${longName}, ${STATE_WORDS[day.state]}${isToday ? ', today' : ''}`;

          const dayClass = [
            styles.day,
            day.state === 'reviewed'
              ? styles.done
              : day.state === 'word'
                ? styles.word
                : day.state === 'off'
                  ? styles.pause
                  : '',
            isToday ? styles.today : '',
          ]
            .filter(Boolean)
            .join(' ');

          return (
            <span
              key={day.date}
              role="listitem"
              aria-label={ariaLabel}
              className={dayClass}
            >
              <span className={styles.circle} aria-hidden="true">
                {day.state === 'reviewed' && <Icon name="check" size={18} strokeWidth={2.2} />}
                {day.state === 'word' && <Icon name="plus" size={18} strokeWidth={2.2} />}
                {day.state === 'off' && <Icon name="snowflake" size={18} strokeWidth={2.2} />}
              </span>
              <span aria-hidden="true">{shortName}</span>
            </span>
          );
        })}
      </div>

      <div className={styles.legend}>
        <span>✓ Reviewed</span>
        <span>+ Word added</span>
        <span>Snowflake: day off</span>
      </div>
    </div>
  );
}
