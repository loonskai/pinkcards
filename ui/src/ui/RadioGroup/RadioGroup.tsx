import { useId, useRef, type KeyboardEvent } from 'react';
import styles from './RadioGroup.module.css';

export type RadioOption<T extends string = string> = {
  id: T;
  label: string;
  description?: string;
  blockedReason?: string;
};

export type RadioGroupProps<T extends string = string> = {
  options: readonly RadioOption<T>[];
  value: T;
  look?: 'plain' | 'card';
  label: string;
  className?: string;
  onChange: (id: T) => void;
};

export function RadioGroup<T extends string = string>({
  options,
  value,
  look = 'plain',
  label,
  className,
  onChange,
}: RadioGroupProps<T>) {
  const baseId = useId();
  const refs = useRef<Array<HTMLButtonElement | null>>([]);

  if (import.meta.env.DEV) {
    if (options.length < 2 || options.length > 6) {
      console.warn('RadioGroup expects 2 to 6 options. Use Combobox for more.');
    }
    if (look === 'plain' && options.some((o) => Boolean(o.description))) {
      console.warn('RadioGroup: description is only allowed in card look.');
    }
  }

  function findNextEnabled(startIndex: number, delta: 1 | -1): number {
    for (let step = 1; step <= options.length; step++) {
      const idx = (startIndex + delta * step + options.length) % options.length;
      if (!options[idx].blockedReason) return idx;
    }
    return startIndex;
  }

  function handleKeyDown(event: KeyboardEvent<HTMLButtonElement>, index: number) {
    let delta: 1 | -1 | null = null;
    if (event.key === 'ArrowDown' || event.key === 'ArrowRight') {
      delta = 1;
    } else if (event.key === 'ArrowUp' || event.key === 'ArrowLeft') {
      delta = -1;
    }
    if (delta !== null) {
      event.preventDefault();
      const nextIdx = findNextEnabled(index, delta);
      const target = options[nextIdx];
      onChange(target.id);
      refs.current[nextIdx]?.focus();
    }
  }

  const groupClasses = [
    look === 'card' ? styles.cardGrid : styles.plainRow,
    className ?? '',
  ]
    .filter(Boolean)
    .join(' ');

  return (
    <div role="radiogroup" aria-label={label} className={groupClasses}>
      {options.map((opt, index) => {
        const selected = opt.id === value;
        const isBlocked = Boolean(opt.blockedReason);
        const reasonId = `${baseId}-reason-${index}`;
        const itemClass = look === 'card' ? styles.choice : styles.plainItem;

        return (
          <div key={opt.id} className={styles.cell}>
            <button
              ref={(el) => {
                refs.current[index] = el;
              }}
              type="button"
              role="radio"
              aria-checked={selected}
              aria-disabled={isBlocked ? true : undefined}
              aria-describedby={isBlocked ? reasonId : undefined}
              title={opt.blockedReason}
              tabIndex={selected ? 0 : -1}
              className={itemClass}
              onClick={isBlocked ? undefined : () => onChange(opt.id)}
              onKeyDown={(e) => handleKeyDown(e, index)}
            >
              <span className={`${styles.dot} ${selected ? styles.dotOn : ''}`} aria-hidden="true" />
              {look === 'card' ? (
                <span className={styles.cardText}>
                  <span className={styles.cardLabel}>{opt.label}</span>
                  {opt.description && (
                    <span className={isBlocked ? styles.blockedDesc : styles.description}>
                      {opt.description}
                    </span>
                  )}
                </span>
              ) : (
                <span className={styles.plainLabel}>{opt.label}</span>
              )}
            </button>
            {opt.blockedReason && (
              <span id={reasonId} hidden>
                {opt.blockedReason}
              </span>
            )}
          </div>
        );
      })}
    </div>
  );
}
