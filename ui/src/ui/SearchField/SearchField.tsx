import { useEffect, useRef, useState, type KeyboardEvent } from 'react';
import { FilterChip } from '../FilterChip/FilterChip';
import { Icon } from '../Icon/Icon';
import { IconButton } from '../IconButton/IconButton';
import { Tag } from '../Tag/Tag';
import styles from './SearchField.module.css';

export type SearchFilter = {
  key: string;
  values: readonly string[];
  label: string;
};

export type SearchValue = {
  text: string;
  filters: readonly SearchFilter[];
};

export type SearchSuggestion = {
  prefix: string;
  description: string;
};

export type SearchFieldProps = {
  value: SearchValue;
  onChange: (value: SearchValue) => void;
  /** Debounce delay after typing, in ms. */
  debounceMs?: number;
  resultCount?: number;
  suggestions?: readonly SearchSuggestion[];
  /** Keep suggestions open (for visual stories). */
  suggestionsOpen?: boolean;
  placeholder?: string;
  className?: string;
};

const LANG_NAMES: Record<string, string> = {
  fr: 'French',
  pl: 'Polish',
  en: 'English',
  de: 'German',
  es: 'Spanish',
  ja: 'Japanese',
  ar: 'Arabic',
};

const KNOWN_KEYS = new Set(['lang', 'source', 'due', 'status']);

function formatFilterLabel(key: string, values: readonly string[]): string {
  if (key === 'lang') {
    return values.map((v) => LANG_NAMES[v.toLowerCase()] ?? v.toUpperCase()).join(', ');
  }
  if (key === 'due') {
    return values.map((v) => (v === 'today' ? 'Due' : `Due: ${v}`)).join(', ');
  }
  return values.map((v) => v.charAt(0).toUpperCase() + v.slice(1)).join(', ');
}

function mergeFilter(
  filters: readonly SearchFilter[],
  key: string,
  val: string,
): SearchFilter[] {
  const existingIdx = filters.findIndex((f) => f.key === key);
  if (existingIdx >= 0 && key === 'lang') {
    const existing = filters[existingIdx];
    const nextVals = existing.values.includes(val)
      ? existing.values
      : [...existing.values, val];
    return filters.map((f, i) =>
      i === existingIdx
        ? { key, values: nextVals, label: formatFilterLabel(key, nextVals) }
        : f,
    );
  }
  return [...filters, { key, values: [val], label: formatFilterLabel(key, [val]) }];
}

export function SearchField({
  value,
  onChange,
  debounceMs = 200,
  resultCount,
  suggestions = [],
  suggestionsOpen,
  placeholder = 'Search cards',
  className,
}: SearchFieldProps) {
  const inputRef = useRef<HTMLInputElement | null>(null);
  const timerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [draftText, setDraftText] = useState(value.text);
  const [draftFilters, setDraftFilters] = useState<readonly SearchFilter[]>(value.filters);
  const [focused, setFocused] = useState(false);
  const [activeIdx, setActiveIdx] = useState(0);

  useEffect(() => {
    setDraftText(value.text);
    setDraftFilters(value.filters);
  }, [value.text, value.filters]);

  useEffect(() => {
    function handleGlobalKey(event: KeyboardEvent | globalThis.KeyboardEvent) {
      if (event.key !== '/') return;
      const target = event.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.isContentEditable)
      ) {
        return;
      }
      event.preventDefault();
      inputRef.current?.focus();
    }
    window.addEventListener('keydown', handleGlobalKey);
    return () => window.removeEventListener('keydown', handleGlobalKey);
  }, []);

  function scheduleEmit(nextText: string, nextFilters: readonly SearchFilter[]) {
    if (timerRef.current) clearTimeout(timerRef.current);
    timerRef.current = setTimeout(() => {
      onChange({ text: nextText, filters: nextFilters });
    }, debounceMs);
  }

  useEffect(() => {
    return () => {
      if (timerRef.current) clearTimeout(timerRef.current);
    };
  }, []);

  function handleTextChange(raw: string) {
    // Parse known filter tokens followed by a space (e.g. "lang:fr ")
    let nextFilters = draftFilters;
    let remaining = raw;
    const tokenRe = /(^|\s)(lang|source|due|status):([^\s]+)\s$/;
    const match = remaining.match(tokenRe);
    if (match && KNOWN_KEYS.has(match[2])) {
      nextFilters = mergeFilter(nextFilters, match[2], match[3]);
      remaining = remaining.slice(0, match.index! + match[1].length);
    }
    setDraftFilters(nextFilters);
    setDraftText(remaining);
    scheduleEmit(remaining, nextFilters);
  }

  function removeFilter(index: number) {
    const nextFilters = draftFilters.filter((_, i) => i !== index);
    setDraftFilters(nextFilters);
    scheduleEmit(draftText, nextFilters);
    inputRef.current?.focus();
  }

  function clearAll() {
    setDraftText('');
    setDraftFilters([]);
    if (timerRef.current) clearTimeout(timerRef.current);
    onChange({ text: '', filters: [] });
    inputRef.current?.focus();
  }

  const showSuggestions =
    suggestionsOpen ?? (focused && suggestions.length > 0 && draftText.trim() === '');

  function handleKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    if (showSuggestions && suggestions.length > 0) {
      if (event.key === 'ArrowDown') {
        event.preventDefault();
        setActiveIdx((i) => (i + 1) % suggestions.length);
        return;
      }
      if (event.key === 'ArrowUp') {
        event.preventDefault();
        setActiveIdx((i) => (i - 1 + suggestions.length) % suggestions.length);
        return;
      }
      if (event.key === 'Enter') {
        event.preventDefault();
        const picked = suggestions[activeIdx];
        if (picked) {
          setDraftText(picked.prefix);
          scheduleEmit(picked.prefix, draftFilters);
        }
        return;
      }
      if (event.key === 'Escape') {
        event.preventDefault();
        setFocused(false);
        return;
      }
    } else if (event.key === 'Escape' && (draftText || draftFilters.length > 0)) {
      event.preventDefault();
      clearAll();
      return;
    }

    if (event.key === 'Backspace' && draftText === '' && draftFilters.length > 0) {
      event.preventDefault();
      removeFilter(draftFilters.length - 1);
    }
  }

  const hasContent = draftText.length > 0 || draftFilters.length > 0;

  return (
    <div className={[styles.wrap, className ?? ''].filter(Boolean).join(' ')}>
      <div className={styles.box}>
        <Icon name="search" size={18} className={styles.icon} />
        {draftFilters.map((f, idx) => (
          <FilterChip
            key={`${f.key}-${idx}`}
            kind="remove"
            label={f.label}
            onChange={() => removeFilter(idx)}
          />
        ))}
        <input
          ref={inputRef}
          type="text"
          className={styles.input}
          value={draftText}
          placeholder={draftFilters.length === 0 ? placeholder : ''}
          aria-label={placeholder}
          onFocus={() => setFocused(true)}
          onBlur={() => setFocused(false)}
          onChange={(e) => handleTextChange(e.target.value)}
          onKeyDown={handleKeyDown}
        />
        {hasContent ? (
          <IconButton icon="close" label="Clear search" onClick={clearAll} />
        ) : (
          <Tag kind="key">/</Tag>
        )}
      </div>

      {showSuggestions && suggestions.length > 0 && (
        <div className={styles.list} role="listbox" aria-label="Filter suggestions">
          {suggestions.map((s, idx) => (
            <button
              key={s.prefix}
              type="button"
              role="option"
              aria-selected={idx === activeIdx}
              className={`${styles.opt} ${idx === activeIdx ? styles.optActive : ''}`}
              onMouseDown={(e) => {
                e.preventDefault();
                setDraftText(s.prefix);
                scheduleEmit(s.prefix, draftFilters);
              }}
            >
              <span className={styles.optText}>
                <strong>{s.prefix}</strong> {s.description}
              </span>
              {idx === activeIdx && <Tag kind="key">↵</Tag>}
            </button>
          ))}
        </div>
      )}

      {resultCount !== undefined && (
        <span role="status" aria-live="polite" className={styles.srOnly}>
          {resultCount === 1 ? '1 result' : `${resultCount} results`}
        </span>
      )}
    </div>
  );
}
