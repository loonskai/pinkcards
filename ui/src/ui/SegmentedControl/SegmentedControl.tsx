import { useRef, type KeyboardEvent } from 'react';
import { Icon, type IconName } from '../Icon/Icon';
import styles from './SegmentedControl.module.css';

export type SegmentedOption<T extends string = string> = {
  id: T;
  label: string;
  icon?: IconName;
};

export type SegmentedControlProps<T extends string = string> = {
  options: readonly SegmentedOption<T>[];
  value: T;
  label: string;
  className?: string;
  onChange: (id: T) => void;
};

export function SegmentedControl<T extends string = string>({
  options,
  value,
  label,
  className,
  onChange,
}: SegmentedControlProps<T>) {
  const buttonRefs = useRef<Array<HTMLButtonElement | null>>([]);

  if (import.meta.env.DEV) {
    if (options.length < 2 || options.length > 4) {
      console.warn('SegmentedControl expects 2 to 4 options.');
    }
    const withIcon = options.filter((o) => Boolean(o.icon)).length;
    if (withIcon > 0 && withIcon < options.length) {
      console.warn('SegmentedControl: either all options or none should have an icon.');
    }
  }

  function handleKeyDown(event: KeyboardEvent<HTMLButtonElement>, index: number) {
    const isRtl =
      typeof document !== 'undefined' &&
      (document.documentElement.dir === 'rtl' ||
        getComputedStyle(event.currentTarget).direction === 'rtl');
    const nextKey = isRtl ? 'ArrowLeft' : 'ArrowRight';
    const prevKey = isRtl ? 'ArrowRight' : 'ArrowLeft';

    let nextIndex: number | null = null;
    if (event.key === nextKey || event.key === 'ArrowDown') {
      nextIndex = (index + 1) % options.length;
    } else if (event.key === prevKey || event.key === 'ArrowUp') {
      nextIndex = (index - 1 + options.length) % options.length;
    }

    if (nextIndex !== null) {
      event.preventDefault();
      const target = options[nextIndex];
      onChange(target.id);
      buttonRefs.current[nextIndex]?.focus();
    }
  }

  const classes = [styles.seg, className ?? ''].filter(Boolean).join(' ');

  return (
    <div role="radiogroup" aria-label={label} className={classes}>
      {options.map((opt, index) => {
        const selected = opt.id === value;
        return (
          <button
            key={opt.id}
            ref={(el) => {
              buttonRefs.current[index] = el;
            }}
            type="button"
            role="radio"
            aria-checked={selected}
            tabIndex={selected ? 0 : -1}
            className={styles.option}
            onClick={() => onChange(opt.id)}
            onKeyDown={(e) => handleKeyDown(e, index)}
          >
            {opt.icon && <Icon name={opt.icon} size={16} />}
            <span>{opt.label}</span>
          </button>
        );
      })}
    </div>
  );
}
