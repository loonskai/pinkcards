import { Icon, type IconName } from '../Icon/Icon';
import styles from './TabBar.module.css';

export type TabBarId = 'today' | 'review' | 'add' | 'cards' | 'settings';

export type TabBarProps = {
  active: TabBarId;
  /** Due card count shown as a dot on Review when > 0. */
  due?: number;
  /** Hide while the keyboard is open or during a review. */
  hidden?: boolean;
  /** Optional localized labels for the 5 tabs. */
  labels?: Partial<Record<TabBarId, string>>;
  hrefs?: Partial<Record<TabBarId, string>>;
  onSelect?: (id: TabBarId) => void;
  className?: string;
};

const ITEMS: readonly { id: TabBarId; defaultLabel: string; icon: IconName }[] = [
  { id: 'today', defaultLabel: 'Today', icon: 'home' },
  { id: 'review', defaultLabel: 'Review', icon: 'sync' },
  { id: 'add', defaultLabel: 'Add', icon: 'plus' },
  { id: 'cards', defaultLabel: 'Cards', icon: 'cards' },
  { id: 'settings', defaultLabel: 'Settings', icon: 'settings' },
];

export function TabBar({
  active,
  due = 0,
  hidden = false,
  labels,
  hrefs,
  onSelect,
  className,
}: TabBarProps) {
  if (hidden) return null;

  return (
    <nav
      aria-label="Main"
      className={[styles.bar, className ?? ''].filter(Boolean).join(' ')}
    >
      {ITEMS.map((item) => {
        const isCurrent = active === item.id;
        const label = labels?.[item.id] ?? item.defaultLabel;
        const showDot = item.id === 'review' && due > 0;
        const href = hrefs?.[item.id] ?? `#${item.id}`;

        return (
          <a
            key={item.id}
            href={href}
            aria-current={isCurrent ? 'page' : undefined}
            className={`${styles.item} ${isCurrent ? styles.active : ''}`}
            onClick={(e) => {
              if (onSelect) {
                e.preventDefault();
                onSelect(item.id);
              }
            }}
          >
            <span className={styles.iconWrap}>
              <Icon name={item.icon} size={22} />
              {showDot && <span className={styles.dot} aria-hidden="true" />}
            </span>
            <span className={styles.label}>{label}</span>
          </a>
        );
      })}
    </nav>
  );
}
