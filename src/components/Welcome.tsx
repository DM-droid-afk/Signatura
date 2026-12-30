import { useMemo } from 'react';
import {
  BookOpen,
  Clock,
  FolderOpen,
  Layers,
  PenLine,
  Plus,
  Settings,
  ShieldCheck,
  Trash2,
} from 'lucide-react';
import type { RecentProject, TemplateInfo } from '../types';
import { relativeTime } from '../lib/stats';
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

export function Welcome({
  recents,
  templates,
  onNew,
  onBrowse,
  onOpenRecent,
  onRemoveRecent,
  onOpenSettings,
}: WelcomeProps) {
  const templateNames = useMemo(() => {
    const map = new Map<string, string>();
    templates.forEach((template) => map.set(template.id, template.name));
    return map;
  }, [templates]);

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
          <p className="kicker">Edición local-first</p>
          <h1>
            Escribe con calma.
            <br />
            <em>Compón con rigor.</em>
          </h1>
          <p className="lead">
            Un taller silencioso para libros completos: escribe por escenas, ordena la
            estructura y compón la página con tipografía editorial. Todo vive en tu disco,
            en carpetas portables que puedes copiar o versionar con Git.
          </p>
          <div className="welcome-actions">
            <button type="button" className="btn btn-primary btn-lg" onClick={onNew}>
              <Plus size={17} /> Nuevo libro
            </button>
            <button type="button" className="btn btn-secondary btn-lg" onClick={onBrowse}>
              <FolderOpen size={17} /> Abrir carpeta…
            </button>
          </div>
        </section>

        <section className="recents-section" aria-label="Libros recientes">
          <div className="section-head">
            <h2>Continuar</h2>
            {recents.length > 0 && (
              <span className="section-count">
                {recents.length} {recents.length === 1 ? 'libro' : 'libros'}
              </span>
            )}
          </div>

          {recents.length === 0 ? (
            <div className="recents-empty">
              <BookOpen size={20} strokeWidth={1.5} />
              <div>
                <p className="recents-empty-title">Aquí aparecerán tus libros</p>
                <p className="recents-empty-text">
                  Crea un libro nuevo con una de las cinco plantillas editoriales o abre una
                  carpeta que ya contenga un <code>signatura.toml</code>.
                </p>
              </div>
            </div>
          ) : (
            <div className="recents-grid">
              {recents.map((entry) => (
                <article
                  key={entry.path}
                  className="recent-card"
                  role="button"
                  tabIndex={0}
                  onClick={() => onOpenRecent(entry)}
                  onKeyDown={(event) => {
                    if (event.key === 'Enter' || event.key === ' ') {
                      event.preventDefault();
                      onOpenRecent(entry);
                    }
                  }}
                >
                  <div className="recent-card-top">
                    <span className="recent-kind">
                      {templateNames.get(entry.template_id) ?? 'Libro'}
                    </span>
                    <button
                      type="button"
                      className="icon-btn ghost recent-remove"
                      title="Quitar de recientes"
                      aria-label={`Quitar ${entry.title} de recientes`}
                      onClick={(event) => {
                        event.stopPropagation();
                        onRemoveRecent(entry.path);
                      }}
                    >
                      <Trash2 size={14} />
                    </button>
                  </div>
                  <h3 className="recent-title">{entry.title}</h3>
                  <p className="recent-author">{entry.author || 'Anónimo'}</p>
                  <p className="recent-path" title={entry.path}>
                    {entry.folder_name}
                  </p>
                  <p className="recent-meta">
                    <Clock size={12} /> {relativeTime(entry.opened_at)}
                  </p>
                </article>
              ))}
            </div>
          )}
        </section>

        <section className="welcome-features" aria-label="Características">
          <div className="feature">
            <ShieldCheck size={18} strokeWidth={1.6} />
            <div>
              <h3>Local-first</h3>
              <p>
                Cada libro es una carpeta con <code>signatura.toml</code>, capítulos en JSON y
                copias de seguridad automáticas. Sin cuentas ni nube.
              </p>
            </div>
          </div>
          <div className="feature">
            <Layers size={18} strokeWidth={1.6} />
            <div>
              <h3>Tipografía real</h3>
              <p>
                Página, márgenes espejo, encabezados alternos, folios romanos y arábigos.
                Fuentes editoriales libres incluidas.
              </p>
            </div>
          </div>
          <div className="feature">
            <PenLine size={18} strokeWidth={1.6} />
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
