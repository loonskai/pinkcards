import { useEffect, useId, useRef } from 'react';
import { Icon } from '../Icon/Icon';
import styles from './Checkbox.module.css';

type LookProps =
  | { look?: 'plain'; checked: boolean | 'some'; description?: never }
  | { look: 'card'; checked: boolean; description?: string };

export type CheckboxProps = LookProps & {
  label: string;
  error?: string;
  className?: string;
  onChange: (checked: boolean) => void;
};

export function Checkbox({
  checked,
  label,
  description,
  look = 'plain',
  error,
  className,
  onChange,
}: CheckboxProps) {
  const id = useId();
  const errorId = useId();
  const inputRef = useRef<HTMLInputElement | null>(null);

  const isSome = checked === 'some';
  const isOn = checked === true;

  useEffect(() => {
    if (inputRef.current) {
      inputRef.current.indeterminate = isSome;
    }
  }, [isSome]);

  const tickClasses = [
    styles.tick,
    isOn || isSome ? styles.tickOn : '',
    error ? styles.tickError : '',
  ]
    .filter(Boolean)
    .join(' ');

  const rootClasses = [
    look === 'card' ? styles.card : styles.plain,
    look === 'card' && isOn ? styles.cardOn : '',
    className ?? '',
  ]
    .filter(Boolean)
    .join(' ');

  return (
    <div className={styles.outer}>
      <label htmlFor={id} className={rootClasses}>
        <input
          ref={inputRef}
          id={id}
          type="checkbox"
          className={styles.native}
          checked={isOn}
          aria-checked={isSome ? 'mixed' : isOn}
          aria-invalid={error ? true : undefined}
          aria-describedby={error ? errorId : undefined}
          onChange={(e) => onChange(e.target.checked)}
        />
        <span className={tickClasses} aria-hidden="true">
          {isOn && <Icon name="check" size={14} strokeWidth={3} />}
          {isSome && <Icon name="minus" size={14} strokeWidth={3} />}
        </span>
        {look === 'card' ? (
          <span className={styles.cardText}>
            <span className={styles.cardLabel}>{label}</span>
            {description && <span className={styles.description}>{description}</span>}
          </span>
        ) : (
          <span className={styles.plainLabel}>{label}</span>
        )}
      </label>
      {error && (
        <span id={errorId} className={styles.errorText} role="alert">
          {error}
        </span>
      )}
    </div>
  );
}
