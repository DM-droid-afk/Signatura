import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import {
  ArrowLeft,
  ArrowRight,
  BookOpen,
  Check,
  Download,
  House,
  ListTree,
  Palette,
  PenLine,
  Settings,
  Sparkles,
  X,
} from 'lucide-react';

interface TourStep {
  id: string;
  target: string;
  title: string;
  body: string;
  icon: ReactNode;
  placement: 'right' | 'left' | 'bottom' | 'top' | 'center';
}

/** Recorrido breve por las zonas principales del taller de escritura. */
const STEPS: TourStep[] = [
  {
    id: 'home',
    target: '[data-tour="home"]',
    title: 'Volver al inicio',
    body: 'Regresa a la estantería para abrir otro libro o crear uno nuevo. Tu libro se guarda antes de salir.',
    icon: <House size={17} />,
    placement: 'bottom',
  },
  {
    id: 'sidebar',
    target: '[data-tour="sidebar"]',
    title: 'Estructura del libro',
    body: 'Organiza partes, capítulos, escenas y preliminares. Arrastra para reordenar, usa + para añadir y la lupa para buscar dentro del libro.',
    icon: <ListTree size={17} />,
    placement: 'right',
  },
  {
    id: 'editor',
    target: '[data-tour="editor"]',
    title: 'El editor',
    body: 'Escribe aquí. La barra superior da formato al texto (negrita, títulos, citas, imágenes…) y la inferior muestra el recuento mientras escribes.',
    icon: <PenLine size={17} />,
    placement: 'center',
  },
  {
    id: 'inspector',
    target: '[data-tour="inspector"]',
    title: 'Panel Libro',
    body: 'Consulta el avance, pide una vista previa compuesta con Typst y cambia a Investigación o Bibliografía para gestionar fichas y fuentes.',
    icon: <BookOpen size={17} />,
    placement: 'left',
  },
  {
    id: 'design',
    target: '[data-tour="design"]',
    title: 'Diseño del libro',
    body: 'Ajusta título, autor, tipografía, márgenes y la portada por capas. Los cambios se reflejan en la vista previa y en la exportación.',
    icon: <Palette size={17} />,
    placement: 'bottom',
  },
  {
    id: 'export',
    target: '[data-tour="export"]',
    title: 'Exportar',
    body: 'Compón y descarga el libro en PDF editorial, EPUB 3, DOCX, Markdown o HTML desde un solo menú.',
    icon: <Download size={17} />,
    placement: 'bottom',
  },
  {
    id: 'focus',
    target: '[data-tour="focus"]',
    title: 'Modo enfoque',
    body: 'Despeja la pantalla para concentrarte en el texto. Puedes elegir en Ajustes qué se oculta: paneles, barra superior o contador.',
    icon: <Sparkles size={17} />,
    placement: 'top',
  },
  {
    id: 'settings',
    target: '[data-tour="settings"]',
    title: 'Ajustes',
    body: 'Tema claro, oscuro o AMOLED, animaciones, tamaño de letra, guardado automático, respaldos y estadísticas. Puedes repetir este recorrido aquí.',
    icon: <Settings size={17} />,
    placement: 'bottom',
  },
];

interface Rect {
  left: number;
  top: number;
  width: number;
  height: number;
  right: number;
  bottom: number;
}

const TOOLTIP_WIDTH = 320;
const TOOLTIP_HEIGHT = 208;

function clamp(value: number, min: number, max: number): number {
  return Math.min(Math.max(value, min), Math.max(min, max));
}

/** Posición del cuadro de ayuda según el hueco disponible alrededor del objetivo. */
function tooltipPosition(rect: Rect | null, placement: TourStep['placement']) {
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  if (!rect || placement === 'center') {
    const base = rect ?? { left: 0, top: 0, width: vw, height: vh, right: vw, bottom: vh };
    const left = clamp(base.left + base.width / 2 - TOOLTIP_WIDTH / 2, 14, vw - TOOLTIP_WIDTH - 14);
    const top = clamp(base.top + base.height / 2 - TOOLTIP_HEIGHT / 2, 14, vh - TOOLTIP_HEIGHT - 14);
    return { left, top };
  }
  let left = rect.left + rect.width / 2 - TOOLTIP_WIDTH / 2;
  let top = rect.bottom + 14;
  if (placement === 'top') {
    top = rect.top - TOOLTIP_HEIGHT - 14;
  } else if (placement === 'right') {
    left = rect.right + 18;
    top = rect.top + rect.height / 2 - TOOLTIP_HEIGHT / 2;
  } else if (placement === 'left') {
    left = rect.left - TOOLTIP_WIDTH - 18;
    top = rect.top + rect.height / 2 - TOOLTIP_HEIGHT / 2;
  }
  // Si el lado elegido no cabe, se prueba el lado contrario.
  if (placement === 'right' && left + TOOLTIP_WIDTH > vw - 12) {
    left = rect.left - TOOLTIP_WIDTH - 18;
    top = rect.top + rect.height / 2 - TOOLTIP_HEIGHT / 2;
  } else if (placement === 'left' && left < 12) {
    left = rect.right + 18;
    top = rect.top + rect.height / 2 - TOOLTIP_HEIGHT / 2;
  }
  return {
    left: clamp(left, 12, vw - TOOLTIP_WIDTH - 12),
    top: clamp(top, 12, vh - TOOLTIP_HEIGHT - 12),
  };
}

/**
 * Mini tutorial animado: ilumina cada zona de la aplicación y explica para qué
 * sirve. Se muestra una sola vez (lo controla App) y se puede saltar.
 */
export function Tour({ onFinish }: { onFinish: () => void }) {
  const [index, setIndex] = useState(0);
  const [rect, setRect] = useState<Rect | null>(null);
  const onFinishRef = useRef(onFinish);
  onFinishRef.current = onFinish;

  // Sólo se incluyen pasos cuyo objetivo esté visible en este tamaño de ventana.
  const steps = useMemo(() => {
    if (typeof document === 'undefined') return STEPS;
    const available = STEPS.filter((step) => {
      const element = document.querySelector(step.target);
      return element && element.getClientRects().length > 0;
    });
    return available.length > 0 ? available : STEPS;
  }, []);

  const safeIndex = Math.min(index, steps.length - 1);
  const step = steps[safeIndex];

  const measure = useCallback(() => {
    if (!step) return;
    const element = document.querySelector(step.target);
    if (!element) {
      setRect(null);
      return;
    }
    const box = element.getBoundingClientRect();
    setRect(
      box.width === 0 && box.height === 0
        ? null
        : {
            left: box.left,
            top: box.top,
            width: box.width,
            height: box.height,
            right: box.right,
            bottom: box.bottom,
          },
    );
  }, [step]);

  useLayoutEffect(() => {
    measure();
    // Se recalcula tras la transición de paneles y al redimensionar.
    const first = window.setTimeout(measure, 60);
    const second = window.setTimeout(measure, 360);
    window.addEventListener('resize', measure);
    window.addEventListener('scroll', measure, true);
    return () => {
      window.clearTimeout(first);
      window.clearTimeout(second);
      window.removeEventListener('resize', measure);
      window.removeEventListener('scroll', measure, true);
    };
  }, [measure]);

  const next = useCallback(() => {
    if (safeIndex >= steps.length - 1) {
      onFinishRef.current();
    } else {
      setIndex(safeIndex + 1);
    }
  }, [safeIndex, steps.length]);

  const previous = useCallback(() => {
    setIndex((value) => Math.max(0, value - 1));
  }, []);

  const skip = useCallback(() => onFinishRef.current(), []);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        skip();
      } else if (event.key === 'ArrowRight' || event.key === 'Enter') {
        if (event.key === 'Enter' && (event.target as HTMLElement | null)?.closest('button')) return;
        event.preventDefault();
        next();
      } else if (event.key === 'ArrowLeft') {
        event.preventDefault();
        previous();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [next, previous, skip]);

  if (!step) return null;
  const position = tooltipPosition(rect, step.placement);
  const isLast = safeIndex === steps.length - 1;

  return (
    <div className="tour-root" role="dialog" aria-modal="true" aria-label="Recorrido por Signatura">
      {rect ? (
        <div
          className="tour-spotlight"
          style={{
            left: rect.left - 4,
            top: rect.top - 4,
            width: rect.width + 8,
            height: rect.height + 8,
          }}
        />
      ) : (
        <div className="tour-backdrop" />
      )}
      <div
        key={step.id}
        className="tour-card"
        style={{ left: position.left, top: position.top, width: TOOLTIP_WIDTH }}
      >
        <div className="tour-card-top">
          <span className="tour-icon" aria-hidden>{step.icon}</span>
          <span className="tour-step-label">
            {safeIndex + 1} / {steps.length}
          </span>
          <button type="button" className="tour-close" onClick={skip} aria-label="Saltar tutorial" title="Saltar tutorial (Esc)">
            <X size={14} />
          </button>
        </div>
        <h3>{step.title}</h3>
        <p>{step.body}</p>
        <div className="tour-card-foot">
          <div className="tour-dots" aria-hidden>
            {steps.map((item, dotIndex) => (
              <span key={item.id} className={dotIndex === safeIndex ? 'is-active' : dotIndex < safeIndex ? 'is-past' : ''} />
            ))}
          </div>
          <div className="tour-actions">
            {safeIndex > 0 && (
              <button type="button" className="tour-btn tour-btn-ghost" onClick={previous}>
                <ArrowLeft size={13} /> Anterior
              </button>
            )}
            <button type="button" className="tour-btn tour-btn-primary" onClick={next}>
              {isLast ? (
                <>
                  <Check size={13} /> Empezar a escribir
                </>
              ) : (
                <>
                  Siguiente <ArrowRight size={13} />
                </>
              )}
            </button>
          </div>
        </div>
        {safeIndex === 0 && (
          <button type="button" className="tour-skip-link" onClick={skip}>
            Saltar recorrido
          </button>
        )}
      </div>
    </div>
  );
}
