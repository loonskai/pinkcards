import { useCallback, useEffect, useRef, useState } from 'react';
import { Button } from '../Button/Button';
import { Icon } from '../Icon/Icon';
import styles from './AudioButton.module.css';

let activeStop: (() => void) | null = null;

export type AudioButtonProps = {
  src?: string;
  label: string;
  autoplay?: boolean;
  speed?: 0.75 | 1;
  onSpeedChange?: (speed: 0.75 | 1) => void;
  /** Controlled visual state (e.g. for loading snapshots). */
  state?: 'ready' | 'playing' | 'loading';
  onPlay?: (src: string, speed: 0.75 | 1) => void;
  onStop?: () => void;
  className?: string;
};

export function AudioButton({
  src,
  label,
  autoplay = false,
  speed = 1,
  onSpeedChange,
  state,
  onPlay,
  onStop,
  className,
}: AudioButtonProps) {
  const [internalState, setInternalState] = useState<'ready' | 'playing' | 'loading'>('ready');
  const audioRef = useRef<HTMLAudioElement | null>(null);

  const effectiveState = state ?? internalState;
  const hasAudio = Boolean(src);

  const stopSelf = useCallback(() => {
    if (audioRef.current) {
      audioRef.current.pause();
      audioRef.current.currentTime = 0;
    }
    setInternalState('ready');
    onStop?.();
  }, [onStop]);

  const startPlay = useCallback(() => {
    if (!src) return;
    if (activeStop && activeStop !== stopSelf) {
      activeStop();
    }
    activeStop = stopSelf;
    setInternalState('playing');
    onPlay?.(src, speed);

    if (typeof Audio !== 'undefined' && !onPlay) {
      const audio = audioRef.current ?? new Audio(src);
      audioRef.current = audio;
      audio.src = src;
      audio.playbackRate = speed;
      audio.onended = () => {
        if (activeStop === stopSelf) activeStop = null;
        setInternalState('ready');
      };
      audio.play().catch(() => {
        setInternalState('ready');
      });
    }
  }, [src, speed, onPlay, stopSelf]);

  const toggle = useCallback(() => {
    if (!hasAudio || effectiveState === 'loading') return;
    if (effectiveState === 'playing') {
      if (activeStop === stopSelf) activeStop = null;
      stopSelf();
    } else {
      startPlay();
    }
  }, [hasAudio, effectiveState, stopSelf, startPlay]);

  useEffect(() => {
    if (autoplay && hasAudio) {
      startPlay();
    }
    return () => {
      if (activeStop === stopSelf) {
        activeStop = null;
      }
    };
  }, [autoplay, hasAudio, startPlay, stopSelf]);

  useEffect(() => {
    function handleKeyDown(event: KeyboardEvent) {
      if (event.key.toLowerCase() !== 'p' || event.ctrlKey || event.metaKey || event.altKey) {
        return;
      }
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
      toggle();
    }
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [toggle]);

  const buttonLabel = effectiveState === 'playing' ? 'Stop' : label;

  return (
    <span className={[styles.wrap, className ?? ''].filter(Boolean).join(' ')}>
      <button
        type="button"
        className={`${styles.btn} ${effectiveState === 'playing' ? styles.playing : styles.filled}`}
        aria-pressed={effectiveState === 'playing' ? true : undefined}
        aria-disabled={!hasAudio ? true : undefined}
        aria-busy={effectiveState === 'loading' ? true : undefined}
        onClick={hasAudio ? toggle : undefined}
      >
        {effectiveState === 'loading' ? (
          <span className={styles.spin} aria-hidden="true" />
        ) : effectiveState === 'playing' ? (
          <Icon name="pause" size={20} />
        ) : (
          <Icon name="speaker" size={20} />
        )}
        <span className={styles.srOnly}>{buttonLabel}</span>
      </button>

      {onSpeedChange && (
        <Button
          variant="secondary"
          size="sm"
          onClick={() => onSpeedChange(speed === 1 ? 0.75 : 1)}
        >
          {speed === 1 ? '0.75×' : '1×'}
        </Button>
      )}
    </span>
  );
}
