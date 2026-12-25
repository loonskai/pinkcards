import iconNightUrl from '../assets/icon-night.svg';
import styles from './Logo.module.css';

export type LogoProps = {
  /** Show only the icon mark without the wordmark. */
  iconOnly?: boolean;
  /** Icon size in px. */
  size?: number;
  className?: string;
};

export function Logo({ iconOnly = false, size = 32, className }: LogoProps) {
  const classes = [styles.logo, className ?? ''].filter(Boolean).join(' ');
  return (
    <span className={classes}>
      <img
        src={iconNightUrl}
        alt=""
        width={size}
        height={size}
        className={styles.mark}
      />
      <span className={iconOnly ? styles.srOnly : styles.wordmark}>wowcabulary</span>
    </span>
  );
}
