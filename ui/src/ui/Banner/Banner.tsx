import type { ReactNode } from 'react';
import { Button } from '../Button/Button';
import { Icon, type IconName } from '../Icon/Icon';
import { IconButton } from '../IconButton/IconButton';
import styles from './Banner.module.css';

export type BannerKind = 'error' | 'info' | 'neutral';

type HideProps =
  | { kind: 'neutral'; onHide?: () => void }
  | { kind: 'error' | 'info'; onHide?: never };

export type BannerProps = HideProps & {
  children: ReactNode;
  action?: { label: string; onClick: () => void };
  icon?: IconName;
  className?: string;
};

const DEFAULT_ICONS: Record<BannerKind, IconName> = {
  error: 'warning',
  info: 'info',
  neutral: 'lock',
};

export function Banner({ kind, children, action, onHide, icon, className }: BannerProps) {
  const iconName = icon ?? DEFAULT_ICONS[kind];
  const classes = [styles.banner, styles[kind], className ?? ''].filter(Boolean).join(' ');

  return (
    <div role={kind === 'error' ? 'alert' : 'status'} className={classes}>
      <Icon name={iconName} size={20} className={styles.icon} />
      <span className={styles.body}>{children}</span>
      {action && (
        <Button
          variant={kind === 'error' ? 'secondary' : 'ghost'}
          size="sm"
          onClick={action.onClick}
        >
          {action.label}
        </Button>
      )}
      {kind === 'neutral' && onHide && (
        <IconButton icon="close" label="Hide" onClick={onHide} />
      )}
    </div>
  );
}
