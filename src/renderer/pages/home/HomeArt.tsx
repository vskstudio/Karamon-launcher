import { useEffect, useRef, useState } from 'preact/hooks';
import poster from '../../assets/art/accueil.webp';
import loop from '../../assets/art/accueil.mp4';
import { gameRunning } from '../../state/tasks';
import { windowVisible } from '../../state/window';
import { artMode } from './artMode';

const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');

function useArtMode() {
  const [failed, setFailed] = useState(false);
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
  const mode = artMode({ failed, reduced, hidden: hidden || !windowVisible.value, running: gameRunning.value });
  return { mode, onError: () => setFailed(true) };
}

export function HomeArt() {
  const videoRef = useRef<HTMLVideoElement>(null);
  const { mode, onError } = useArtMode();

  useEffect(() => {
    const video = videoRef.current;
    if (mode === 'playing') void video?.play().catch(() => undefined);
    else video?.pause();
  }, [mode]);

  return (
    <>
      <img class="home__art" src={poster} alt="" />
      {mode === 'still' ? null : (
        <video
          ref={videoRef}
          class="home__art"
          src={loop}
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
