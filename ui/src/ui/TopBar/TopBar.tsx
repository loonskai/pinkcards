import { useEffect, useRef, useState } from 'react';
import { Icon } from '../Icon/Icon';
import { IconButton } from '../IconButton/IconButton';
import { Tag } from '../Tag/Tag';
import styles from './TopBar.module.css';

export type ThemeChoice = 'light' | 'dark' | 'system';

export type TopBarProps = {
  search?: boolean;
  searchValue?: string;
  onSearchChange?: (value: string) => void;
  unread?: number;
  user: { name: string; picture?: string };
  theme?: ThemeChoice;
  onThemeChange?: (theme: ThemeChoice) => void;
  onNotificationsClick?: () => void;
  onAccountClick?: () => void;
  className?: string;
};

const THEME_LABELS: Record<ThemeChoice, string> = {
  light: 'Light',
  dark: 'Dark',
  system: 'Same as device',
};

export function TopBar({
  search = true,
  searchValue = '',
  onSearchChange,
  unread = 0,
  user,
  theme = 'light',
  onThemeChange,
  onNotificationsClick,
  onAccountClick,
  className,
}: TopBarProps) {
  const inputRef = useRef<HTMLInputElement | null>(null);
  const [themeOpen, setThemeOpen] = useState(false);

  useEffect(() => {
    if (!search) return;
    function onKeyDown(event: KeyboardEvent) {
      if (event.key !== '/') return;
      const target = event.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.isContentEditable)
      ) {
        return;
      }
      event.preventDefault();
      inputRef.current?.focus();
    }
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [search]);

  function selectTheme(next: ThemeChoice) {
    setThemeOpen(false);
    if (next === 'light' || next === 'dark') {
      document.documentElement.dataset.theme = next;
    }
    onThemeChange?.(next);
  }

  const initial = user.name.trim().charAt(0).toUpperCase() || '?';

  return (
    <header className={[styles.bar, className ?? ''].filter(Boolean).join(' ')}>
      {search ? (
        <label className={styles.searchBox}>
          <Icon name="search" size={18} className={styles.searchIcon} />
          <input
            ref={inputRef}
            type="search"
            className={styles.searchInput}
            placeholder="Search cards"
            aria-label="Search cards"
            value={searchValue}
            onChange={(e) => onSearchChange?.(e.target.value)}
          />
          <Tag kind="key">/</Tag>
        </label>
      ) : (
        <span className={styles.spacer} />
      )}

      <div className={styles.themeWrap}>
        <IconButton
          icon={theme === 'dark' ? 'moon' : 'sun'}
          label={`Theme: ${theme}`}
          filled
          onClick={() => setThemeOpen((o) => !o)}
        />
        {themeOpen && (
          <div role="menu" aria-label="Theme" className={styles.menu}>
            {(['light', 'dark', 'system'] as const).map((choice) => (
              <button
                key={choice}
                type="button"
                role="menuitemradio"
                aria-checked={theme === choice}
                className={styles.menuItem}
                onClick={() => selectTheme(choice)}
              >
                <span>{THEME_LABELS[choice]}</span>
                {theme === choice && <Icon name="check" size={16} />}
              </button>
            ))}
          </div>
        )}
      </div>

      <IconButton
        icon="bell"
        label="Notifications"
        filled
        count={unread > 0 ? unread : undefined}
        onClick={() => onNotificationsClick?.()}
      />

      <button
        type="button"
        className={styles.avatar}
        aria-label={`Account, ${user.name}`}
        onClick={onAccountClick}
      >
        {user.picture ? (
          <img src={user.picture} alt="" className={styles.avatarImg} />
        ) : (
          initial
        )}
      </button>
    </header>
  );
}
