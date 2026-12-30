import type { CoverAlign, CoverBackground, CoverLayer } from '../types';
import { COVER_BACKGROUNDS } from '../lib/tree';

/** Colores de una portada (hex). */
export interface CoverPalette {
  paper: string;
  ink: string;
  accent: string;
}

/** Datos mínimos para dibujar una portada en miniatura. */
export interface BookCoverData {
  title: string;
  subtitle: string;
  author: string;
  publisher: string;
  year: number;
  cover_background: CoverBackground;
  cover_layers: CoverLayer[];
  /** Imagen de fondo opcional: ruta relativa (no se usa aquí) o data URL. */
  cover_image?: string;
}

function layerText(layer: CoverLayer, book: BookCoverData): string {
  if (layer.text.trim()) return layer.text.trim();
  switch (layer.role) {
    case 'title':
      return book.title.trim() || 'Libro sin título';
    case 'subtitle':
      return book.subtitle.trim();
    case 'author':
      return book.author.trim() || 'Anónimo';
    case 'publisher':
      return book.publisher.trim();
    case 'year':
      return book.year > 0 ? String(book.year) : '';
    default:
      return '';
  }
}

/** Convierte la alineación del modelo Rust a un valor CSS válido. */
function textAlignFor(align: CoverAlign): 'left' | 'center' | 'right' {
  return align === 'left' || align === 'right' ? align : 'center';
}

/**
 * Portada en miniatura dibujada con CSS a partir de los datos reales del libro.
 *
 * Respeta las capas personalizadas de la portada (posición, tamaño, color y
 * estilo) o reproduce la composición editorial clásica si no las hay. Los
 * tamaños usan unidades de contenedor (`cqw`), así que la portada escala igual
 * en la estantería y en la vista grande del libro destacado.
 */
export function BookCover({
  book,
  palette,
  backgroundImage,
  className = '',
}: {
  book: BookCoverData;
  /** Paleta explícita (p. ej. la de la plantilla cuando aún no hay resumen). */
  palette?: CoverPalette;
  /** Data URL de la imagen de fondo (tiene prioridad sobre `book.cover_image`). */
  backgroundImage?: string;
  className?: string;
}) {
  const preset = COVER_BACKGROUNDS.find((item) => item.id === book.cover_background) ?? COVER_BACKGROUNDS[0];
  const colors = palette ?? preset;
  const image = (backgroundImage ?? book.cover_image ?? '').trim();
  const layers = (book.cover_layers ?? [])
    .map((layer) => ({ layer, text: layerText(layer, book) }))
    .filter((item) => item.text.trim() !== '');

  return (
    <div
      className={`book-cover ${className} ${image ? 'has-image' : ''}`}
      style={{ background: colors.paper, color: colors.ink }}
      aria-hidden
    >
      {image && <img className="book-cover-image" src={image} alt="" draggable={false} />}
      {layers.length > 0 ? (
        <div className="book-cover-layers">
          {layers.map(({ layer, text }) => (
            <span
              key={layer.id}
              className="book-cover-layer"
              style={{
                top: `${Math.min(100, Math.max(0, layer.y_percent))}%`,
                textAlign: textAlignFor(layer.align),
                fontSize: `${Math.min(200, Math.max(4, layer.size_pt)) * 0.2525}cqw`,
                color: layer.color.trim() || colors.ink,
                fontWeight: layer.bold ? 700 : 400,
                fontStyle: layer.italic ? 'italic' : 'normal',
                fontFamily: layer.font.trim()
                  ? `"${layer.font.trim()}", var(--font-display)`
                  : undefined,
              }}
            >
              {text}
            </span>
          ))}
        </div>
      ) : (
        <div className="book-cover-auto">
          {book.publisher.trim() && (
            <span className="book-cover-publisher" style={{ color: colors.accent }}>
              {book.publisher}
            </span>
          )}
          <div className="book-cover-center">
            <strong>{book.title.trim() || 'Libro sin título'}</strong>
            {book.subtitle.trim() && (
              <>
                <i style={{ background: colors.accent }} />
                <span className="book-cover-subtitle">{book.subtitle}</span>
              </>
            )}
          </div>
          <div className="book-cover-author">
            <i style={{ background: colors.accent }} />
            <span>{book.author.trim() || 'Anónimo'}</span>
            {book.year > 0 && <small style={{ color: colors.accent }}>{book.year}</small>}
          </div>
        </div>
      )}
    </div>
  );
}
