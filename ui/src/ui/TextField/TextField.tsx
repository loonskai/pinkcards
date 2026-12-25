import { useEffect, useId, useState } from 'react';
import { Icon } from '../Icon/Icon';
import styles from './TextField.module.css';

type FeedbackProps =
  | { error: string; warning?: never; readOnly?: false }
  | { warning: string; error?: never; readOnly?: boolean }
  | { error?: never; warning?: never; readOnly?: boolean };

type KindMultilineProps =
  | { kind: 'secret'; multiline?: false; rows?: never }
  | { kind?: 'text' | 'email'; multiline?: boolean; rows?: number };

export type TextFieldProps = FeedbackProps &
  KindMultilineProps & {
    label: string;
    value: string;
    placeholder?: string;
    hint?: string;
    /** Optional validator checked on blur, and on every change once invalid. */
    validate?: (value: string) => string | undefined;
    /** How long "Copied" stays visible on secret fields, in ms. */
    copiedFor?: number;
    onCopy?: (value: string) => Promise<void> | void;
    onBlur?: () => void;
    className?: string;
    onChange: (value: string) => void;
  };

export function TextField({
  label,
  value,
  placeholder,
  hint,
  error,
  warning,
  multiline = false,
  rows = 3,
  kind = 'text',
  readOnly = false,
  validate,
  copiedFor = 4000,
  onCopy,
  onBlur,
  className,
  onChange,
}: TextFieldProps) {
  const id = useId();
  const feedbackId = useId();
  const hintId = useId();
  const [touched, setTouched] = useState(false);
  const [validationError, setValidationError] = useState<string | undefined>(undefined);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), copiedFor);
    return () => clearTimeout(timer);
  }, [copied, copiedFor]);

  const activeError = error ?? (touched ? validationError : undefined);
  const activeWarning = !activeError ? warning : undefined;

  const describedBy =
    [activeError || activeWarning ? feedbackId : '', hint ? hintId : '']
      .filter(Boolean)
      .join(' ') || undefined;

  function handleChange(next: string) {
    onChange(next);
    if (touched && validate) {
      setValidationError(validate(next));
    }
  }

  function handleBlur() {
    if (validate) {
      setTouched(true);
      setValidationError(validate(value));
    }
    onBlur?.();
  }

  async function handleCopy() {
    try {
      if (onCopy) {
        await onCopy(value);
      } else if (typeof navigator !== 'undefined' && navigator.clipboard) {
        await navigator.clipboard.writeText(value);
      }
      setCopied(true);
    } catch {
      setCopied(true);
    }
  }

  const boxClasses = [
    styles.box,
    multiline ? styles.area : '',
    activeError ? styles.error : activeWarning ? styles.warn : '',
    readOnly ? styles.readonly : '',
  ]
    .filter(Boolean)
    .join(' ');

  const inputClasses = [
    styles.input,
    kind === 'secret' ? styles.mono : '',
    multiline ? styles.textarea : '',
  ]
    .filter(Boolean)
    .join(' ');

  return (
    <div className={[styles.field, className ?? ''].filter(Boolean).join(' ')}>
      <label htmlFor={id} className={styles.label}>
        {label}
      </label>
      {activeError && (
        <span id={feedbackId} className={`${styles.msg} ${styles.msgError}`} role="alert">
          <Icon name="warning" size={18} />
          <span>{activeError}</span>
        </span>
      )}
      {activeWarning && (
        <span id={feedbackId} className={`${styles.msg} ${styles.msgWarn}`}>
          <Icon name="info" size={18} />
          <span>{activeWarning}</span>
        </span>
      )}
      <div className={boxClasses}>
        {multiline ? (
          <textarea
            id={id}
            className={inputClasses}
            value={value}
            rows={rows}
            placeholder={placeholder}
            readOnly={readOnly}
            aria-invalid={activeError ? true : undefined}
            aria-describedby={describedBy}
            onChange={(e) => handleChange(e.target.value)}
            onBlur={handleBlur}
          />
        ) : (
          <input
            id={id}
            type={kind === 'email' ? 'email' : 'text'}
            className={inputClasses}
            value={value}
            placeholder={placeholder}
            readOnly={readOnly}
            aria-invalid={activeError ? true : undefined}
            aria-describedby={describedBy}
            onChange={(e) => handleChange(e.target.value)}
            onBlur={handleBlur}
          />
        )}
        {kind === 'secret' && (
          <button
            type="button"
            className={styles.copyBtn}
            aria-label={copied ? 'Copied' : 'Copy'}
            onClick={handleCopy}
          >
            <Icon name={copied ? 'check' : 'copy'} size={18} />
            {copied && <span className={styles.copiedText}>Copied</span>}
          </button>
        )}
      </div>
      {hint && (
        <span id={hintId} className={styles.hint}>
          {hint}
        </span>
      )}
    </div>
  );
}
