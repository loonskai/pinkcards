import { useEffect, useRef, type KeyboardEvent } from 'react';
import { Button } from '../Button/Button';
import { IconButton } from '../IconButton/IconButton';
import styles from './AnswerField.module.css';

const DEFAULT_LETTERS: Record<string, readonly string[]> = {
  fr: ['é', 'è', 'ê', 'ç', 'à'],
  pl: ['ą', 'ć', 'ę', 'ł', 'ń', 'ó', 'ś', 'ź', 'ż'],
  de: ['ä', 'ö', 'ü', 'ß'],
  es: ['á', 'é', 'í', 'ó', 'ú', 'ñ'],
  ar: ['أ', 'إ', 'آ', 'ة', 'ى', 'ئ'],
};

export type MicState = 'off' | 'ready' | 'listening' | 'blocked';

export type AnswerFieldProps = {
  value: string;
  onChange: (value: string) => void;
  onCheck: (value: string) => void;
  lang: string;
  mic?: MicState;
  onMicToggle?: () => void;
  letters?: readonly string[];
  autoFocus?: boolean;
  className?: string;
};

export function AnswerField({
  value,
  onChange,
  onCheck,
  lang,
  mic = 'ready',
  onMicToggle,
  letters,
  autoFocus = false,
  className,
}: AnswerFieldProps) {
  const inputRef = useRef<HTMLInputElement | null>(null);
  const composingRef = useRef(false);

  const baseLang = lang.toLowerCase().split('-')[0];
  const rowLetters = letters ?? DEFAULT_LETTERS[baseLang] ?? [];

  useEffect(() => {
    if (autoFocus) {
      inputRef.current?.focus();
    }
  }, [autoFocus]);

  function handleChange(next: string) {
    if (mic === 'listening') {
      onMicToggle?.();
    }
    onChange(next);
  }

  function handleKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key === 'Escape' && mic === 'listening') {
      event.preventDefault();
      onMicToggle?.();
      return;
    }
    if (event.key === 'Enter') {
      if (composingRef.current || event.nativeEvent.isComposing) return;
      event.preventDefault();
      onCheck(value);
    }
  }

  function insertLetter(ch: string) {
    const el = inputRef.current;
    if (!el) {
      handleChange(value + ch);
      return;
    }
    const start = el.selectionStart ?? value.length;
    const end = el.selectionEnd ?? value.length;
    const next = value.slice(0, start) + ch + value.slice(end);
    handleChange(next);
    const nextPos = start + ch.length;
    requestAnimationFrame(() => {
      el.focus();
      el.setSelectionRange(nextPos, nextPos);
    });
  }

  return (
    <div className={[styles.root, className ?? ''].filter(Boolean).join(' ')}>
      <div className={styles.row}>
        <div className={styles.box}>
          <input
            ref={inputRef}
            type="text"
            lang={lang}
            className={styles.input}
            value={mic === 'listening' ? '' : value}
            placeholder={mic === 'listening' ? 'Listening…' : 'Type the word'}
            aria-label="Answer"
            autoComplete="off"
            autoCorrect="off"
            autoCapitalize="none"
            spellCheck={false}
            onChange={(e) => handleChange(e.target.value)}
            onKeyDown={handleKeyDown}
            onCompositionStart={() => {
              composingRef.current = true;
            }}
            onCompositionEnd={() => {
              composingRef.current = false;
            }}
          />
        </div>

        {mic === 'ready' && (
          <IconButton
            icon="mic"
            label="Say it"
            filled
            size="lg"
            onClick={() => onMicToggle?.()}
          />
        )}
        {mic === 'listening' && (
          <IconButton
            icon="mic"
            label="Stop listening"
            pressed
            size="lg"
            onClick={() => onMicToggle?.()}
          />
        )}
        {mic === 'blocked' && (
          <IconButton
            icon="mic"
            label="Say it"
            size="lg"
            blockedReason="Allow the microphone in the browser to speak."
            onClick={() => {}}
          />
        )}

        {mic !== 'listening' && (
          <Button variant="primary" size="lg" onClick={() => onCheck(value)}>
            Check
          </Button>
        )}
      </div>

      {mic === 'blocked' && (
        <span className={styles.hint}>Allow the microphone in the browser to speak.</span>
      )}

      {mic !== 'listening' && rowLetters.length > 0 && (
        <div className={styles.letters} role="group" aria-label="Special letters">
          {rowLetters.map((ch) => (
            <button
              key={ch}
              type="button"
              className={styles.letterBtn}
              aria-label={`Insert ${ch}`}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => insertLetter(ch)}
            >
              {ch}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
