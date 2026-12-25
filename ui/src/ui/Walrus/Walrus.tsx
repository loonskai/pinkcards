import asleepUrl from '../assets/walrus/asleep.svg';
import asleepDarkUrl from '../assets/walrus/asleep-dark.svg';
import catchingUrl from '../assets/walrus/catching.svg';
import catchingDarkUrl from '../assets/walrus/catching-dark.svg';
import cheeringUrl from '../assets/walrus/cheering.svg';
import cheeringDarkUrl from '../assets/walrus/cheering-dark.svg';
import cosyUrl from '../assets/walrus/cosy.svg';
import cosyDarkUrl from '../assets/walrus/cosy-dark.svg';
import helloUrl from '../assets/walrus/hello.svg';
import helloDarkUrl from '../assets/walrus/hello-dark.svg';
import lookingUrl from '../assets/walrus/looking.svg';
import lookingDarkUrl from '../assets/walrus/looking-dark.svg';
import newCardUrl from '../assets/walrus/new-card.svg';
import newCardDarkUrl from '../assets/walrus/new-card-dark.svg';
import peekingUrl from '../assets/walrus/peeking.svg';
import peekingDarkUrl from '../assets/walrus/peeking-dark.svg';
import pointingUrl from '../assets/walrus/pointing.svg';
import pointingDarkUrl from '../assets/walrus/pointing-dark.svg';
import proudUrl from '../assets/walrus/proud.svg';
import proudDarkUrl from '../assets/walrus/proud-dark.svg';
import readingUrl from '../assets/walrus/reading.svg';
import readingDarkUrl from '../assets/walrus/reading-dark.svg';
import thinkingUrl from '../assets/walrus/thinking.svg';
import thinkingDarkUrl from '../assets/walrus/thinking-dark.svg';
import writingUrl from '../assets/walrus/writing.svg';
import writingDarkUrl from '../assets/walrus/writing-dark.svg';
import styles from './Walrus.module.css';

export const WALRUS_POSES = {
  asleep: { light: asleepUrl, dark: asleepDarkUrl },
  catching: { light: catchingUrl, dark: catchingDarkUrl },
  cheering: { light: cheeringUrl, dark: cheeringDarkUrl },
  cosy: { light: cosyUrl, dark: cosyDarkUrl },
  hello: { light: helloUrl, dark: helloDarkUrl },
  looking: { light: lookingUrl, dark: lookingDarkUrl },
  'new-card': { light: newCardUrl, dark: newCardDarkUrl },
  peeking: { light: peekingUrl, dark: peekingDarkUrl },
  pointing: { light: pointingUrl, dark: pointingDarkUrl },
  proud: { light: proudUrl, dark: proudDarkUrl },
  reading: { light: readingUrl, dark: readingDarkUrl },
  thinking: { light: thinkingUrl, dark: thinkingDarkUrl },
  writing: { light: writingUrl, dark: writingDarkUrl },
} as const;

export type WalrusPose = keyof typeof WALRUS_POSES;

export type WalrusProps = {
  pose: WalrusPose;
  size?: number;
  alt?: string;
  className?: string;
};

export function Walrus({ pose, size = 96, alt = '', className }: WalrusProps) {
  const { light, dark } = WALRUS_POSES[pose];
  const classes = [styles.wrap, className ?? ''].filter(Boolean).join(' ');
  return (
    <span className={classes} style={{ width: size, height: size }}>
      <img src={light} alt={alt} width={size} height={size} className={styles.light} />
      <img src={dark} alt={alt} width={size} height={size} className={styles.dark} />
    </span>
  );
}
