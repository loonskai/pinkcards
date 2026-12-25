import { createContext, useContext, type ReactNode } from 'react';
import styles from './Card.module.css';

const InsideCardContext = createContext(false);

type GlowPaddingProps =
  | { glow: true; padding?: 'md' }
  | { glow?: false; padding?: 'none' | 'md' };

export type CardProps = GlowPaddingProps & {
  as?: 'section' | 'article' | 'div';
  title?: string;
  children: ReactNode;
  className?: string;
};

export function Card({
  glow = false,
  padding = 'md',
  as: Tag = 'section',
  title,
  children,
  className,
}: CardProps) {
  const isNested = useContext(InsideCardContext);
  if (import.meta.env.DEV && isNested) {
    console.warn('Card must contain surfaces, never another Card.');
  }

  const classes = [
    styles.card,
    glow ? styles.glow : '',
    padding === 'none' ? styles.padNone : styles.padMd,
    className ?? '',
  ]
    .filter(Boolean)
    .join(' ');

  return (
    <InsideCardContext.Provider value={true}>
      <Tag className={classes} aria-label={title}>
        {children}
      </Tag>
    </InsideCardContext.Provider>
  );
}
