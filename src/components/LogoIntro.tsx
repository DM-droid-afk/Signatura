import { useEffect, useRef, useState } from 'react';
import { BrandMark } from './BrandMark';

// La intro de arranque sólo se reproduce una vez por sesión de la aplicación.
let introPlayed = false;

/** Reserva la intro de arranque; devuelve `false` si ya se reprodujo. */
export function claimIntro(): boolean {
  if (introPlayed) return false;
  introPlayed = true;
  return true;
}

/**
 * Intro del logotipo: la marca se dibuja trazo a trazo, aparece el nombre y se
 * desvanece para dejar paso a la pantalla siguiente. Se usa al arrancar la app
 * y también como transición entre el inicio y un libro (y viceversa). Se puede
 * saltar con clic o cualquier tecla.
 */
export function LogoIntro({
  onDone,
  variant = 'startup',
}: {
  onDone: () => void;
  /** `transition` aparece ya opaca para cubrir el cambio de pantalla. */
  variant?: 'startup' | 'transition';
}) {
  const [leaving, setLeaving] = useState(false);
  const leavingRef = useRef(false);
  const onDoneRef = useRef(onDone);
  onDoneRef.current = onDone;

  useEffect(() => {
    let fadeTimer: number | undefined;
    const skip = () => {
      if (leavingRef.current) return;
      leavingRef.current = true;
      setLeaving(true);
      fadeTimer = window.setTimeout(() => onDoneRef.current(), 420);
    };
    const total = window.setTimeout(skip, 1750);
    window.addEventListener('pointerdown', skip);
    window.addEventListener('keydown', skip);
    return () => {
      window.clearTimeout(total);
      if (fadeTimer) window.clearTimeout(fadeTimer);
      window.removeEventListener('pointerdown', skip);
      window.removeEventListener('keydown', skip);
    };
  }, []);

  return (
    <div
      className={`logo-intro is-${variant} ${leaving ? 'is-leaving' : ''}`}
      role="presentation"
    >
      <div className="logo-intro-inner">
        <div className="logo-intro-mark">
          <BrandMark size={88} animated />
        </div>
        <div className="logo-intro-word">Signatura</div>
        <div className="logo-intro-rule" aria-hidden />
        <div className="logo-intro-tag">taller de libros</div>
      </div>
      <span className="logo-intro-hint">Haz clic para entrar</span>
    </div>
  );
}
