import type { ReactNode } from 'react';
import { Button } from '../Button/Button';
import { Card } from '../Card/Card';
import { Walrus, type WalrusPose } from '../Walrus/Walrus';
import styles from './EmptyState.module.css';

type VisualProps =
  | { pose: WalrusPose; preview?: never }
  | { preview: ReactNode; pose?: never }
  | { pose?: never; preview?: never };

export type EmptyStateProps = VisualProps & {
  title: string;
  text: string;
  action: {
    label: string;
    variant?: 'primary' | 'secondary';
    onClick: () => void;
  };
  className?: string;
};

export function EmptyState({ title, text, action, pose, preview, className }: EmptyStateProps) {
  return (
    <Card as="section" title={title} className={[styles.root, className ?? ''].filter(Boolean).join(' ')}>
      <div className={styles.inner}>
        {pose && <Walrus pose={pose} size={88} />}
        {preview && (
          <div className={styles.preview} aria-hidden="true">
            {preview}
          </div>
        )}
        <h3 className={styles.title}>{title}</h3>
        <p className={styles.text}>{text}</p>
        <Button variant={action.variant ?? 'primary'} onClick={action.onClick}>
          {action.label}
        </Button>
      </div>
    </Card>
  );
}
