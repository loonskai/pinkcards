import styles from './Tag.module.css';

export type TagKind = 'tag' | 'level' | 'language' | 'key';

export type TagProps = {
  kind?: TagKind;
  children: string;
  className?: string;
  /** Not allowed: Tag is never clickable. Use FilterChip instead. */
  onClick?: never;
};

export function Tag({ kind = 'tag', children, className }: TagProps) {
  const classes = [styles.base, styles[kind], className ?? ''].filter(Boolean).join(' ');

  if (kind === 'key') {
    return <kbd className={classes}>{children}</kbd>;
  }

  if (kind === 'language') {
    const match = children.match(/^([A-Z]{2,3})\s+(.+)$/);
    if (match) {
      return (
        <span className={classes}>
          <b className={styles.code}>{match[1]}</b>
          <span>{match[2]}</span>
        </span>
      );
    }
  }

  return <span className={classes}>{children}</span>;
}
