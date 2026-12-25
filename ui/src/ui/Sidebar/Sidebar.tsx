import { useState } from 'react';
import { Icon, type IconName } from '../Icon/Icon';
import { IconButton } from '../IconButton/IconButton';
import { Logo } from '../Logo/Logo';
import { ProgressBar } from '../ProgressBar/ProgressBar';
import { StatusPill, type StatusKind } from '../StatusPill/StatusPill';
import { Tag } from '../Tag/Tag';
import styles from './Sidebar.module.css';

export type SidebarPage = 'today' | 'review' | 'cards' | 'settings';

export type SidebarNavItem = {
  id: SidebarPage;
  label: string;
  icon: IconName;
};

export type SidebarSource = {
  id: string;
  name: string;
  status: StatusKind;
  detail?: string;
  onClick?: () => void;
};

export type SidebarSettingsGroup = {
  title: string;
  items: readonly { id: string; label: string; active?: boolean; onClick?: () => void }[];
};

export type SidebarProps = {
  active: SidebarPage;
  items?: readonly SidebarNavItem[];
  sources: readonly SidebarSource[];
  settingsGroups?: readonly SidebarSettingsGroup[];
  usage?: { used: number; total: number };
  due?: number;
  collapsed?: boolean;
  onNavigate?: (page: SidebarPage) => void;
  className?: string;
};

const DEFAULT_ITEMS: readonly SidebarNavItem[] = [
  { id: 'today', label: 'Today', icon: 'home' },
  { id: 'review', label: 'Review', icon: 'sync' },
  { id: 'cards', label: 'Cards', icon: 'cards' },
  { id: 'settings', label: 'Settings', icon: 'settings' },
];

export function Sidebar({
  active,
  items = DEFAULT_ITEMS,
  sources,
  settingsGroups,
  usage,
  due = 0,
  collapsed = false,
  onNavigate,
  className,
}: SidebarProps) {
  const [sourcesOpen, setSourcesOpen] = useState(true);
  const problemSources = sources.filter((s) => s.status === 'lost' || s.status === 'look');

  const topItems = items.filter((i) => i.id !== 'settings');
  const settingsItem = items.find((i) => i.id === 'settings');

  if (collapsed) {
    return (
      <nav
        aria-label="Main"
        className={[styles.nav, styles.narrow, className ?? ''].filter(Boolean).join(' ')}
      >
        <div className={styles.narrowLogo}>
          <Logo iconOnly size={32} />
        </div>
        {items.map((item) => {
          const isCurrent = item.id === active;
          return (
            <IconButton
              key={item.id}
              icon={item.icon}
              label={item.label}
              className={isCurrent ? styles.narrowActive : undefined}
              onClick={() => onNavigate?.(item.id)}
            />
          );
        })}
        {usage && (
          <div className={styles.narrowUsage}>
            <ProgressBar
              label="Monthly cards"
              kind="allowance"
              value={usage.used}
              max={usage.total}
              bare
            />
          </div>
        )}
      </nav>
    );
  }

  return (
    <nav
      aria-label="Main"
      className={[styles.nav, className ?? ''].filter(Boolean).join(' ')}
    >
      <div className={styles.brand}>
        <Logo size={32} />
      </div>

      {topItems.map((item) => {
        const isCurrent = item.id === active;
        return (
          <a
            key={item.id}
            href={`#${item.id}`}
            className={styles.navItem}
            aria-current={isCurrent ? 'page' : undefined}
            onClick={(e) => {
              e.preventDefault();
              onNavigate?.(item.id);
            }}
          >
            <Icon name={item.icon} size={18} />
            <span className={styles.grow}>{item.label}</span>
            {item.id === 'review' && due > 0 && <Tag kind="tag">{String(due)}</Tag>}
          </a>
        );
      })}

      {active === 'settings' && settingsGroups && settingsGroups.length > 0 ? (
        <div className={styles.section}>
          {settingsGroups.map((group) => (
            <div key={group.title} className={styles.settingsGroup}>
              <span className={styles.groupLabel}>{group.title}</span>
              {group.items.map((entry) => (
                <a
                  key={entry.id}
                  href={`#settings-${entry.id}`}
                  className={styles.navItem}
                  aria-current={entry.active ? 'page' : undefined}
                  onClick={(e) => {
                    e.preventDefault();
                    entry.onClick?.();
                  }}
                >
                  <span className={styles.grow}>{entry.label}</span>
                </a>
              ))}
            </div>
          ))}
        </div>
      ) : (
        sources.length > 0 && (
          <div className={styles.section}>
            <button
              type="button"
              className={styles.groupToggle}
              aria-expanded={sourcesOpen}
              onClick={() => setSourcesOpen((o) => !o)}
            >
              <span className={styles.groupLabel}>Sources</span>
              <Icon name="chevron-down" size={14} className={sourcesOpen ? '' : styles.foldedIcon} />
            </button>

            {sourcesOpen ? (
              sources.map((src) => (
                <a
                  key={src.id}
                  href={`#source-${src.id}`}
                  className={styles.navItem}
                  onClick={(e) => {
                    e.preventDefault();
                    src.onClick?.();
                  }}
                >
                  <Icon name="link" size={18} />
                  <span className={styles.grow}>{src.name}</span>
                  {src.status === 'syncing' ? (
                    <StatusPill status="syncing" compact detail={src.detail} subject={src.name} />
                  ) : (
                    <StatusPill status={src.status} compact subject={src.name} />
                  )}
                </a>
              ))
            ) : (
              problemSources.length > 0 && (
                <div className={styles.foldedWarning}>
                  <Icon name="warning" size={14} />
                  <span>
                    {problemSources.length === 1
                      ? '1 needs a look'
                      : `${problemSources.length} need a look`}
                  </span>
                </div>
              )
            )}
          </div>
        )
      )}

      {usage && (
        <div className={styles.usage}>
          <span className={styles.usageText}>
            {usage.used} of {usage.total} cards this month
          </span>
          <ProgressBar
            label="Cards this month"
            kind="allowance"
            value={usage.used}
            max={usage.total}
            bare
          />
        </div>
      )}

      {settingsItem && (
        <a
          href="#settings"
          className={styles.navItem}
          aria-current={active === 'settings' ? 'page' : undefined}
          onClick={(e) => {
            e.preventDefault();
            onNavigate?.('settings');
          }}
        >
          <Icon name={settingsItem.icon} size={18} />
          <span className={styles.grow}>{settingsItem.label}</span>
        </a>
      )}
    </nav>
  );
}
