import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  ArrowRight,
  Clock,
  FolderOpen,
  Plus,
  Settings,
  Trash2,
} from 'lucide-react';
import { api, isTauriRuntime } from '../api';
import { useSettings } from '../lib/SettingsContext';
import { formatNumber, relativeTime } from '../lib/stats';
import type { ProjectSummary, RecentProject, TemplateInfo } from '../types';
import { BookCover, type BookCoverData, type CoverPalette } from './BookCover';
import { BrandMark } from './BrandMark';
import { ThemeToggle } from './ThemeToggle';

interface WelcomeProps {
  recents: RecentProject[];
  templates: TemplateInfo[];
  onNew: () => void;
  onBrowse: () => void;
  onOpenRecent: (entry: RecentProject) => void;
  onRemoveRecent: (path: string) => void;
  onOpenSettings: () => void;
}

function templatePalette(template: TemplateInfo | undefined): CoverPalette | undefined {
  if (!template) return undefined;
  return {
    paper: template.swatch_paper,
    ink: template.swatch_ink,
    accent: template.swatch_accent,
  };
}

/** Datos de portada para un reciente: el resumen real si existe o un respaldo. */
function recentBook(entry: RecentProject, summary?: ProjectSummary | null): BookCoverData {
  if (summary) return summary;
  return {
    title: entry.title,
    subtitle: '',
    author: entry.author,
    publisher: '',
    year: 0,
    cover_background: 'ink',
    cover_layers: [],
  };
}

function readingTime(words: number, wordsPerMinute: number): string {
  if (words <= 0) return '0 min';
  const minutes = Math.ceil(words / Math.max(1, wordsPerMinute));
  if (minutes < 60) return `${minutes} min`;
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  return rest ? `${hours} h ${rest} min` : `${hours} h`;
}

export function Welcome({
  recents,
  templates,
  onNew,
  onBrowse,
  onOpenRecent,
  onRemoveRecent,
  onOpenSettings,
}: WelcomeProps) {
  const { settings } = useSettings();

  // Libro cuya portada se está abriendo: la animación se ve antes de entrar al
  // editor (la transición del logotipo la lanza App al recibir el aviso).
  const [opening, setOpening] = useState<{ path: string; source: 'card' | 'showcase' } | null>(null);
  const openTimer = useRef<number | undefined>(undefined);
  useEffect(
    () => () => {
      if (openTimer.current) window.clearTimeout(openTimer.current);
    },
    [],
  );

  const startOpen = useCallback(
    (entry: RecentProject, source: 'card' | 'showcase') => {
      if (opening) return;
      const reduced = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;
      // Sin animaciones (ajuste o sistema) se abre de inmediato.
      if (!settings.animations || reduced) {
        onOpenRecent(entry);
        return;
      }
      setOpening({ path: entry.path, source });
      openTimer.current = window.setTimeout(() => {
        setOpening(null);
        onOpenRecent(entry);
      }, 640);
    },
    [onOpenRecent, opening, settings.animations],
  );

  // Resúmenes ligeros de cada libro reciente para las portadas y el extracto.
  const [summaries, setSummaries] = useState<Record<string, ProjectSummary | null>>({});
  useEffect(() => {
    if (!isTauriRuntime() || recents.length === 0) {
      setSummaries({});
      return;
    }
    let cancelled = false;
    setSummaries({});
    api
      .projectSummaries(recents.map((entry) => entry.path))
      .then((entries) => {
        if (cancelled) return;
        const map: Record<string, ProjectSummary | null> = {};
        for (const entry of entries) map[entry.path] = entry.summary;
        setSummaries(map);
      })
      .catch(() => {
        /* si falla la lectura se muestran las portadas de respaldo */
      });
    return () => {
      cancelled = true;
    };
  }, [recents]);

  const templateMap = useMemo(() => {
    const map = new Map<string, TemplateInfo>();
    templates.forEach((template) => map.set(template.id, template));
    return map;
  }, [templates]);

  const featured = recents[0] ?? null;
  const featuredSummary = featured ? summaries[featured.path] ?? null : null;
  const totalWords = useMemo(
    () =>
      recents.reduce((sum, entry) => sum + (summaries[entry.path]?.words ?? 0), 0),
    [recents, summaries],
  );

  const showcaseOpening =
    featured !== null && opening?.source === 'showcase' && opening.path === featured.path;

  return (
    <div className="welcome">
      <header className="welcome-top">
        <div className="brand">
          <BrandMark size={24} />
          <span className="brand-name">Signatura</span>
          <span className="brand-tag">taller de libros</span>
        </div>
        <div className="welcome-top-actions">
          <ThemeToggle />
          <button
            type="button"
            className="icon-btn"
            title="Ajustes"
            aria-label="Abrir ajustes"
            onClick={onOpenSettings}
          >
            <Settings size={17} />
          </button>
        </div>
      </header>

      <main className="welcome-main">
        <section className="welcome-hero">
          <div className="hero-copy">
            <p className="kicker">Taller de libros · edición local</p>
            <h1>
              La página en blanco,
              <br />
              <em>con oficio de imprenta.</em>
            </h1>
            <p className="lead">
              Signatura reúne manuscrito, estructura, investigación y composición tipográfica
              en una carpeta tuya. Sin cuentas, sin nube, sin ruido: sólo el libro y su oficio.
            </p>
            <div className="welcome-actions">
              <button type="button" className="btn btn-primary btn-lg" onClick={onNew}>
                <Plus size={17} /> Nuevo libro
              </button>
              <button type="button" className="btn btn-secondary btn-lg" onClick={onBrowse}>
                <FolderOpen size={17} /> Abrir carpeta…
              </button>
            </div>
            <p className="hero-ledger">
              {recents.length > 0 ? (
                <>
                  <span>
                    <strong>{recents.length}</strong>{' '}
                    {recents.length === 1 ? 'libro en la estantería' : 'libros en la estantería'}
                  </span>
                  {totalWords > 0 && (
                    <span>
                      <strong>{formatNumber(totalWords)}</strong> palabras escritas
                    </span>
                  )}
                  {totalWords > 0 && (
                    <span>
                      <strong>{readingTime(totalWords, settings.readingSpeed)}</strong> de lectura
                    </span>
                  )}
                </>
              ) : (
                <span>Tu primera página empieza con un clic.</span>
              )}
            </p>
          </div>

          <aside className="hero-showcase" aria-label="Vista previa del último libro">
            {featured ? (
              <>
                <button
                  type="button"
                  className={`showcase-book ${showcaseOpening ? 'is-opening' : ''}`}
                  title={`Continuar «${featured.title}»`}
                  aria-label={`Abrir ${featured.title}`}
                  aria-busy={showcaseOpening}
                  onClick={() => startOpen(featured, 'showcase')}
                >
                  <BookCover
                    book={recentBook(featured, featuredSummary)}
                    palette={
                      featuredSummary
                        ? undefined
                        : templatePalette(templateMap.get(featured.template_id))
                    }
                  />
                </button>
                <div className="showcase-meta">
                  <span className="showcase-label">Último abierto</span>
                  <strong className="showcase-title">{featured.title}</strong>
                  <span className="showcase-author">{featured.author || 'Anónimo'}</span>
                  <span className="showcase-stats">
                    {featuredSummary
                      ? `${formatNumber(featuredSummary.words)} palabras · ${featuredSummary.chapters} cap. · ${featuredSummary.scenes} esc.`
                      : templateMap.get(featured.template_id)?.name ?? 'Libro'}
                  </span>
                  <button
                    type="button"
                    className="btn btn-secondary btn-sm showcase-continue"
                    onClick={() => startOpen(featured, 'showcase')}
                  >
                    Continuar <ArrowRight size={13} />
                  </button>
                </div>
              </>
            ) : (
              <div className="showcase-empty">
                <div className="showcase-ghost" aria-hidden>
                  <BookCover
                    book={{
                      title: 'Tu próximo libro',
                      subtitle: '',
                      author: '',
                      publisher: 'Signatura',
                      year: 0,
                      cover_background: 'ink',
                      cover_layers: [],
                    }}
                  />
                </div>
                <span className="showcase-label">Estantería vacía</span>
                <strong className="showcase-title">Tu primer lomo</strong>
                <span className="showcase-author">Crea un libro o abre una carpeta existente.</span>
              </div>
            )}
          </aside>
        </section>

        <section className="recents-section" aria-label="Libros recientes">
          <div className="section-head">
            <div>
              <p className="kicker">Estantería</p>
              <h2>Tus libros</h2>
            </div>
            {recents.length > 0 && (
              <span className="section-count">
                {recents.length} {recents.length === 1 ? 'libro' : 'libros'}
              </span>
            )}
          </div>

          {recents.length === 0 ? (
            <div className="shelf-empty">
              <div className="shelf-empty-covers" aria-hidden>
                {templates.slice(0, 5).map((template) => (
                  <span
                    key={template.id}
                    className="shelf-empty-cover"
                    style={{ background: template.swatch_paper, color: template.swatch_ink }}
                  >
                    <i style={{ background: template.swatch_accent }} />
                    <em>{template.name}</em>
                  </span>
                ))}
              </div>
              <div>
                <p className="shelf-empty-title">
                  Aquí aparecerán tus libros, con su portada y su avance
                </p>
                <p className="shelf-empty-text">
                  Empieza con una de las cinco plantillas editoriales o abre una carpeta que ya
                  contenga un <code>signatura.toml</code>. Cada libro mostrará su portada real,
                  sus palabras y su última edición.
                </p>
              </div>
            </div>
          ) : (
            <div className="shelf-grid">
              {recents.map((entry) => {
                const summary = summaries[entry.path] ?? null;
                // Sólo marcamos como no disponible cuando el backend respondió.
                const answered = Object.prototype.hasOwnProperty.call(summaries, entry.path);
                const missing = answered && summary === null;
                const template = templateMap.get(entry.template_id);
                const cardOpening =
                  opening?.source === 'card' && opening.path === entry.path;
                return (
                  <article
                    key={entry.path}
                    className={`book-card ${missing ? 'is-missing' : ''} ${
                      cardOpening ? 'is-opening' : ''
                    }`}
                    role="button"
                    tabIndex={0}
                    aria-busy={cardOpening}
                    onClick={() => startOpen(entry, 'card')}
                    onKeyDown={(event) => {
                      if (event.key === 'Enter' || event.key === ' ') {
                        event.preventDefault();
                        startOpen(entry, 'card');
                      }
                    }}
                  >
                    <div className="book-card-cover">
                      <BookCover
                        book={recentBook(entry, summary)}
                        palette={summary ? undefined : templatePalette(template)}
                      />
                      <span className="book-card-open">Abrir</span>
                      {missing && <span className="book-card-missing">Carpeta no encontrada</span>}
                      <button
                        type="button"
                        className="icon-btn book-card-remove"
                        title="Quitar de recientes"
                        aria-label={`Quitar ${entry.title} de recientes`}
                        onClick={(event) => {
                          event.stopPropagation();
                          onRemoveRecent(entry.path);
                        }}
                      >
                        <Trash2 size={13} />
                      </button>
                    </div>
                    <div className="book-card-info">
                      <h3 className="book-card-title">{entry.title}</h3>
                      <p className="book-card-author">{entry.author || 'Anónimo'}</p>
                      {summary?.excerpt && (
                        <p className="book-card-excerpt">«{summary.excerpt}»</p>
                      )}
                      <p className="book-card-meta">
                        {summary
                          ? `${formatNumber(summary.words)} palabras${
                              summary.chapters ? ` · ${summary.chapters} cap.` : ''
                            }${summary.scenes ? ` · ${summary.scenes} esc.` : ''}`
                          : template?.name ?? 'Libro'}
                      </p>
                      <p className="book-card-time">
                        <Clock size={11} /> {relativeTime(entry.opened_at)}
                      </p>
                    </div>
                  </article>
                );
              })}
            </div>
          )}
        </section>

        <section className="welcome-features" aria-label="Características">
          <div className="feature">
            <span className="feature-index" aria-hidden>I</span>
            <div>
              <h3>Tu disco, tu biblioteca</h3>
              <p>
                Cada libro es una carpeta portable con <code>signatura.toml</code>, capítulos en
                JSON y copias de seguridad. Sin cuentas ni nube.
              </p>
            </div>
          </div>
          <div className="feature">
            <span className="feature-index" aria-hidden>II</span>
            <div>
              <h3>Tipografía de imprenta</h3>
              <p>
                Página, márgenes espejo, encabezados alternos, folios romanos y arábigos.
                Fuentes editoriales libres incluidas.
              </p>
            </div>
          </div>
          <div className="feature">
            <span className="feature-index" aria-hidden>III</span>
            <div>
              <h3>Compuesto con Typst</h3>
              <p>
                Vista previa paginada mientras escribes y exportación a PDF con marcadores,
                índice automático y portada.
              </p>
            </div>
          </div>
        </section>
      </main>
    </div>
  );
}
