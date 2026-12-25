import { Icon, type IconName } from '../Icon/Icon';
import styles from './PlayButton.module.css';

export type PlayButtonProps = {
  /** Include card count and minutes, e.g. "Start review, 24 cards, about 6 minutes". */
  label: string;
  icon?: IconName;
  className?: string;
  onClick: () => void;
};

export function PlayButton({ label, icon = 'play', className, onClick }: PlayButtonProps) {
  return (
    <button
      type="button"
      className={[styles.play, className ?? ''].filter(Boolean).join(' ')}
      onClick={onClick}
    >
      <Icon name={icon} size={44} strokeWidth={1.6} />
      <span className={styles.srOnly}>{label}</span>
    </button>
  );
}
