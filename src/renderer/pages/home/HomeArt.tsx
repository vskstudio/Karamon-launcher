import { useCallback, useEffect, useRef, useState } from 'preact/hooks';
import christmas from '../../assets/art/accueil-noel.webp';
import poster from '../../assets/art/accueil.webp';
import loop from '../../assets/art/accueil.mp4';
import { gameRunning } from '../../state/tasks';
import { windowVisible } from '../../state/window';
import { artMode } from './artMode';
import { canPlayLoop, loopSource } from './loopSource';
import { isChristmas } from './playState';

const CHRISTMAS_SCENE = false;

const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');

function useArtMode() {
  const [failed, setFailed] = useState(() => !canPlayLoop());
  const [hidden, setHidden] = useState(document.hidden);
  const [reduced, setReduced] = useState(reducedMotion.matches);
  useEffect(() => {
    const onVisibility = () => setHidden(document.hidden);
    const onMotion = () => setReduced(reducedMotion.matches);
    document.addEventListener('visibilitychange', onVisibility);
    reducedMotion.addEventListener('change', onMotion);
    return () => {
      document.removeEventListener('visibilitychange', onVisibility);
      reducedMotion.removeEventListener('change', onMotion);
    };
  }, []);
  const onError = useCallback(() => setFailed(true), []);
  const mode = artMode({ failed, reduced, hidden: hidden || !windowVisible.value, running: gameRunning.value });
  return { mode, onError };
}

export function HomeArt() {
  const videoRef = useRef<HTMLVideoElement>(null);
  const { mode, onError } = useArtMode();
  const [source, setSource] = useState<string | null>(null);
  const still = mode === 'still';

  useEffect(() => {
    if (still) return undefined;
    let url: string | null = null;
    let left = false;
    const release = () => {
      if (url?.startsWith('blob:')) URL.revokeObjectURL(url);
    };
    void loopSource(loop).then((ready) => {
      url = ready;
      if (left) release();
      else setSource(ready);
    }, onError);
    return () => {
      left = true;
      release();
      setSource(null);
    };
  }, [still, onError]);

  useEffect(() => {
    const video = videoRef.current;
    if (mode === 'playing') void video?.play().catch(() => undefined);
    else video?.pause();
  }, [mode, source]);

  if (CHRISTMAS_SCENE && isChristmas(new Date())) return <img class="home__art" src={christmas} alt="" />;
  return (
    <>
      <img class="home__art" src={poster} alt="" />
      {still || !source ? null : (
        <video
          ref={videoRef}
          class="home__art"
          src={source}
          muted
          loop
          playsInline
          disablePictureInPicture
          tabIndex={-1}
          aria-hidden="true"
          onError={onError}
        />
      )}
    </>
  );
}
