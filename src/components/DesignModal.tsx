import { useEffect, useRef, useState, type DragEvent, type FormEvent } from 'react';
import { Check, ImagePlus, LoaderCircle, Plus, RotateCcw, Trash2 } from 'lucide-react';
import { api, errorMessage } from '../api';
import { fileToDataUrl, isImageFile } from '../lib/images';
import { COVER_BACKGROUNDS, HEADER_MODES, LANGUAGES, PAGE_SIZES } from '../lib/tree';
import { CITATION_STYLE_LABEL, COVER_ALIGNMENTS, COVER_ROLE_LABEL } from '../types';
import type {
  BookMeta,
  CitationStyle,
  CoverAlign,
  CoverBackground,
  CoverConfig,
  CoverLayer,
  CoverLayerRole,
  CitationsConfig,
  HeaderFooterConfig,
  PageConfig,
  ProjectFile,
  TypographyConfig,
} from '../types';
import { BookCover } from './BookCover';
import { Modal } from './Modal';

const CITATION_STYLES = Object.keys(CITATION_STYLE_LABEL) as CitationStyle[];
const COVER_ROLES = Object.keys(COVER_ROLE_LABEL) as CoverLayerRole[];

function newLayerId(): string {
  if (typeof crypto !== 'undefined' && 'randomUUID' in crypto) {
    return crypto.randomUUID();
  }
  return `capa-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
}

interface DesignModalProps {
  meta: ProjectFile;
  fonts: string[];
  onClose: () => void;
  onSaved: (meta: ProjectFile) => void;
}

export function DesignModal({ meta, fonts, onClose, onSaved }: DesignModalProps) {
  const [draft, setDraft] = useState<ProjectFile>(() => structuredClone(meta));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  // Imagen de fondo de la portada: subida por archivo o arrastre, con vista previa.
  const [previewImage, setPreviewImage] = useState('');
  const [imageBusy, setImageBusy] = useState(false);
  const [dragOver, setDragOver] = useState(false);
  const fileInputRef = useRef<HTMLInputElement>(null);
  const page = draft.design.page;
  const type = draft.design.typography;
  const cover = COVER_BACKGROUNDS.find((item) => item.id === draft.design.cover.background) ?? COVER_BACKGROUNDS[0];
  const familyOptions = [...new Set([type.body_font, type.heading_font, type.mono_font, ...fonts].filter(Boolean))]
    .sort((a, b) => a.localeCompare(b, 'es'));

  const patchBook = (patch: Partial<BookMeta>) => setDraft((current) => ({
    ...current,
    book: { ...current.book, ...patch },
  }));
  const patchPage = (patch: Partial<PageConfig>) => setDraft((current) => ({
    ...current,
    design: { ...current.design, page: { ...current.design.page, ...patch } },
  }));
  const patchType = (patch: Partial<TypographyConfig>) => setDraft((current) => ({
    ...current,
    design: { ...current.design, typography: { ...current.design.typography, ...patch } },
  }));
  const patchHeaderFooter = (patch: Partial<HeaderFooterConfig>) => setDraft((current) => ({
    ...current,
    design: { ...current.design, header_footer: { ...current.design.header_footer, ...patch } },
  }));
  const patchCover = (background: CoverBackground) => setDraft((current) => ({
    ...current,
    design: { ...current.design, cover: { ...current.design.cover, background } },
  }));
  const patchCoverConfig = (patch: Partial<CoverConfig>) => setDraft((current) => ({
    ...current,
    design: { ...current.design, cover: { ...current.design.cover, ...patch } },
  }));
  const updateLayer = (id: string, patch: Partial<CoverLayer>) => setDraft((current) => ({
    ...current,
    design: {
      ...current.design,
      cover: {
        ...current.design.cover,
        layers: current.design.cover.layers.map((layer) =>
          layer.id === id ? { ...layer, ...patch } : layer,
        ),
      },
    },
  }));
  const addLayer = () => setDraft((current) => ({
    ...current,
    design: {
      ...current.design,
      cover: {
        ...current.design.cover,
        layers: [
          ...current.design.cover.layers,
          {
            id: newLayerId(),
            role: 'text' as CoverLayerRole,
            text: '',
            y_percent: 50,
            align: 'center' as CoverAlign,
            size_pt: 12,
            font: '',
            color: '',
            bold: false,
            italic: false,
          },
        ],
      },
    },
  }));
  const removeLayer = (id: string) => setDraft((current) => ({
    ...current,
    design: {
      ...current.design,
      cover: {
        ...current.design.cover,
        layers: current.design.cover.layers.filter((layer) => layer.id !== id),
      },
    },
  }));
  // Carga la vista previa cada vez que cambia la imagen de fondo del borrador.
  useEffect(() => {
    const path = draft.design.cover.background_image.trim();
    if (!path) {
      setPreviewImage('');
      return;
    }
    let cancelled = false;
    api
      .readAsset(path)
      .then((dataUrl) => {
        if (!cancelled) setPreviewImage(dataUrl);
      })
      .catch(() => {
        // La vista previa se queda vacía si el archivo ya no está en assets/.
        if (!cancelled) setPreviewImage('');
      });
    return () => {
      cancelled = true;
    };
  }, [draft.design.cover.background_image]);

  const importBackgroundFile = async (file: File) => {
    if (!isImageFile(file)) {
      setError('El archivo debe ser una imagen PNG, JPG, GIF, WebP o SVG.');
      return;
    }
    setImageBusy(true);
    setError('');
    try {
      const dataUrl = await fileToDataUrl(file);
      const asset = await api.importImageBase64(file.name, dataUrl);
      // Se muestra al instante; el efecto anterior la recarga desde assets/.
      setPreviewImage(dataUrl);
      patchCoverConfig({ background_image: asset.path });
    } catch (reason) {
      setError(`No se pudo importar la imagen: ${errorMessage(reason)}`);
    } finally {
      setImageBusy(false);
    }
  };

  const onBackgroundDrop = (event: DragEvent<HTMLDivElement>) => {
    event.preventDefault();
    setDragOver(false);
    const file = Array.from(event.dataTransfer.files).find(isImageFile);
    if (file) void importBackgroundFile(file);
    else setError('Suelta un archivo de imagen (PNG, JPG, GIF, WebP o SVG).');
  };
  const citations = draft.design.citations ?? { style: 'apa7' as CitationStyle, show_bibliography: true };
  const patchCitations = (patch: Partial<CitationsConfig>) => setDraft((current) => ({
    ...current,
    design: {
      ...current.design,
      citations: { ...(current.design.citations ?? citations), ...patch },
    },
  }));

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (!draft.book.title.trim() || !draft.book.author.trim()) {
      setError('El título y el autor no pueden quedar vacíos.');
      return;
    }
    setBusy(true);
    setError('');
    try {
      const saved = await api.saveMeta({
        ...draft,
        book: {
          ...draft.book,
          title: draft.book.title.trim(),
          author: draft.book.author.trim(),
          subtitle: draft.book.subtitle.trim(),
          publisher: draft.book.publisher.trim(),
          language: draft.book.language.trim() || 'es',
          isbn: draft.book.isbn.trim(),
          description: draft.book.description.trim(),
        },
      });
      onSaved(saved);
    } catch (reason) {
      setError(errorMessage(reason));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal
      title="Diseño del libro"
      subtitle="Ajusta los datos y la composición. Los cambios se guardan en la carpeta del proyecto."
      onClose={onClose}
      busy={busy}
      width={920}
      footer={
        <>
          <span className="modal-foot-note">Cambios aplicados también a la próxima exportación PDF.</span>
          <div className="modal-foot-actions">
            <button type="button" className="btn btn-ghost" onClick={onClose} disabled={busy}>Cancelar</button>
            <button type="submit" form="design-form" className="btn btn-primary" disabled={busy}>
              {busy ? <LoaderCircle size={14} className="spin" /> : <Check size={14} />}
              {busy ? 'Guardando…' : 'Guardar diseño'}
            </button>
          </div>
        </>
      }
    >
      <form id="design-form" className="design-layout" onSubmit={(event) => void submit(event)}>
        <div className="design-controls">
          <section className="design-section">
            <div className="design-section-title"><span>Datos del libro</span><span>Portada y metadatos</span></div>
            <div className="form-grid two">
              <label className="field"><span className="field-label">Título</span><input data-autofocus value={draft.book.title} onChange={(event) => patchBook({ title: event.target.value })} maxLength={200} /></label>
              <label className="field"><span className="field-label">Autor</span><input value={draft.book.author} onChange={(event) => patchBook({ author: event.target.value })} maxLength={160} /></label>
              <label className="field"><span className="field-label">Subtítulo</span><input value={draft.book.subtitle} onChange={(event) => patchBook({ subtitle: event.target.value })} maxLength={200} /></label>
              <label className="field"><span className="field-label">Editorial o sello</span><input value={draft.book.publisher} onChange={(event) => patchBook({ publisher: event.target.value })} maxLength={160} /></label>
              <label className="field"><span className="field-label">Idioma</span><select value={draft.book.language} onChange={(event) => patchBook({ language: event.target.value })}>
                {!LANGUAGES.some((language) => language.code === draft.book.language) && <option value={draft.book.language}>{draft.book.language}</option>}
                {LANGUAGES.map((language) => <option key={language.code} value={language.code}>{language.label}</option>)}
              </select></label>
              <label className="field"><span className="field-label">ISBN <em>(opcional)</em></span><input value={draft.book.isbn} onChange={(event) => patchBook({ isbn: event.target.value })} maxLength={32} /></label>
              <label className="field design-description"><span className="field-label">Descripción <em>(opcional)</em></span><textarea rows={3} value={draft.book.description} onChange={(event) => patchBook({ description: event.target.value })} maxLength={2000} /></label>
            </div>
          </section>

          <section className="design-section">
            <div className="design-section-title"><span>Página</span><span>Formato y márgenes</span></div>
            <div className="form-grid two">
              <label className="field"><span className="field-label">Tamaño</span><select value={page.size} onChange={(event) => patchPage({ size: event.target.value as PageConfig['size'] })}>
                {PAGE_SIZES.map((size) => <option key={size.id} value={size.id}>{size.label}</option>)}
              </select></label>
              <label className="field"><span className="field-label">Año</span><input type="number" min={0} max={9999} value={draft.book.year} onChange={(event) => patchBook({ year: Number(event.target.value) })} /></label>
              {page.size === 'custom' && <>
                <NumberField label="Ancho" value={page.custom_width_mm} min={80} max={500} step={1} suffix="mm" onChange={(value) => patchPage({ custom_width_mm: value })} />
                <NumberField label="Alto" value={page.custom_height_mm} min={80} max={500} step={1} suffix="mm" onChange={(value) => patchPage({ custom_height_mm: value })} />
              </>}
              <NumberField label="Margen superior" value={page.margin_top_mm} min={5} max={80} step={1} suffix="mm" onChange={(value) => patchPage({ margin_top_mm: value })} />
              <NumberField label="Margen inferior" value={page.margin_bottom_mm} min={5} max={80} step={1} suffix="mm" onChange={(value) => patchPage({ margin_bottom_mm: value })} />
              <NumberField label={page.mirror_margins ? 'Margen interior' : 'Margen izquierdo'} value={page.margin_inside_mm} min={5} max={80} step={1} suffix="mm" onChange={(value) => patchPage({ margin_inside_mm: value })} />
              <NumberField label={page.mirror_margins ? 'Margen exterior' : 'Margen derecho'} value={page.margin_outside_mm} min={5} max={80} step={1} suffix="mm" onChange={(value) => patchPage({ margin_outside_mm: value })} />
              {page.mirror_margins && <NumberField label="Medianil" value={page.gutter_mm} min={0} max={30} step={1} suffix="mm" onChange={(value) => patchPage({ gutter_mm: value })} />}
            </div>
            <label className="design-check"><input type="checkbox" checked={page.mirror_margins} onChange={(event) => patchPage({ mirror_margins: event.target.checked })} /><span><strong>Páginas espejo</strong><small>Intercambia márgenes interiores y exteriores en páginas pares.</small></span></label>
          </section>

          <section className="design-section">
            <div className="design-section-title"><span>Tipografía</span><span>Texto y jerarquía</span></div>
            <div className="form-grid two">
              <label className="field"><span className="field-label">Fuente del cuerpo</span><select value={type.body_font} onChange={(event) => patchType({ body_font: event.target.value })}>{familyOptions.map((font) => <option key={font} value={font}>{font}</option>)}</select></label>
              <label className="field"><span className="field-label">Fuente de títulos</span><select value={type.heading_font} onChange={(event) => patchType({ heading_font: event.target.value })}>{familyOptions.map((font) => <option key={font} value={font}>{font}</option>)}</select></label>
              <label className="field"><span className="field-label">Fuente monoespaciada</span><select value={type.mono_font} onChange={(event) => patchType({ mono_font: event.target.value })}>{familyOptions.map((font) => <option key={font} value={font}>{font}</option>)}</select></label>
              <NumberField label="Tamaño de cuerpo" value={type.body_size_pt} min={7} max={20} step={0.5} suffix="pt" onChange={(value) => patchType({ body_size_pt: value })} />
              <NumberField label="Interlineado" value={type.line_height} min={1.1} max={2.4} step={0.05} suffix="×" onChange={(value) => patchType({ line_height: value })} />
              <NumberField label="Sangría de primera línea" value={type.first_line_indent_em} min={0} max={5} step={0.25} suffix="em" onChange={(value) => patchType({ first_line_indent_em: value })} />
              <NumberField label="Espacio entre párrafos" value={type.paragraph_spacing_em} min={0} max={2.5} step={0.1} suffix="em" onChange={(value) => patchType({ paragraph_spacing_em: value })} />
              <label className="field"><span className="field-label">Alineación de títulos</span><select value={type.chapter_title_align} onChange={(event) => patchType({ chapter_title_align: event.target.value as TypographyConfig['chapter_title_align'] })}><option value="left">Izquierda</option><option value="center">Centrada</option></select></label>
            </div>
            <div className="design-check-row">
              <label className="design-check"><input type="checkbox" checked={type.justify} onChange={(event) => patchType({ justify: event.target.checked })} /><span><strong>Texto justificado</strong></span></label>
              <label className="design-check"><input type="checkbox" checked={type.hyphenate} onChange={(event) => patchType({ hyphenate: event.target.checked })} /><span><strong>División silábica</strong></span></label>
            </div>
          </section>

          <section className="design-section">
            <div className="design-section-title"><span>Encabezados y folios</span><span>Pares e impares</span></div>
            <div className="form-grid two">
              <label className="field"><span className="field-label">Encabezado en páginas pares</span><select value={draft.design.header_footer.even_header} onChange={(event) => patchHeaderFooter({ even_header: event.target.value as HeaderFooterConfig['even_header'] })}>{HEADER_MODES.map((mode) => <option key={mode.id} value={mode.id}>{mode.label}</option>)}</select></label>
              <label className="field"><span className="field-label">Encabezado en páginas impares</span><select value={draft.design.header_footer.odd_header} onChange={(event) => patchHeaderFooter({ odd_header: event.target.value as HeaderFooterConfig['odd_header'] })}>{HEADER_MODES.map((mode) => <option key={mode.id} value={mode.id}>{mode.label}</option>)}</select></label>
            </div>
            <div className="design-check-row">
              <label className="design-check"><input type="checkbox" checked={draft.design.header_footer.show_header} onChange={(event) => patchHeaderFooter({ show_header: event.target.checked })} /><span><strong>Mostrar encabezados</strong></span></label>
              <label className="design-check"><input type="checkbox" checked={draft.design.header_footer.show_page_number} onChange={(event) => patchHeaderFooter({ show_page_number: event.target.checked })} /><span><strong>Mostrar folios</strong></span></label>
              <label className="design-check"><input type="checkbox" checked={draft.design.header_footer.roman_preliminaries} onChange={(event) => patchHeaderFooter({ roman_preliminaries: event.target.checked })} /><span><strong>Números romanos en preliminares</strong></span></label>
              <label className="design-check"><input type="checkbox" checked={draft.design.header_footer.restart_page_at_body} onChange={(event) => patchHeaderFooter({ restart_page_at_body: event.target.checked })} /><span><strong>Reiniciar numeración al cuerpo</strong></span></label>
              <label className="design-check"><input type="checkbox" checked={draft.design.header_footer.hide_chapter_first_page} onChange={(event) => patchHeaderFooter({ hide_chapter_first_page: event.target.checked })} /><span><strong>Ocultar folio en apertura de capítulo</strong></span></label>
            </div>
          </section>

          <section className="design-section">
            <div className="design-section-title"><span>Fondo de portada</span><span>Paleta editorial</span></div>
            <div className="cover-swatches" role="radiogroup" aria-label="Fondo de portada">
              {COVER_BACKGROUNDS.map((option) => (
                <button key={option.id} type="button" role="radio" aria-checked={draft.design.cover.background === option.id} className={`cover-swatch ${draft.design.cover.background === option.id ? 'is-selected' : ''}`} onClick={() => patchCover(option.id)}>
                  <span className="cover-swatch-chip" style={{ background: option.paper, color: option.ink }}><i style={{ background: option.accent }} />Aa</span>
                  <span>{option.label}</span>
                </button>
              ))}
            </div>
            <div
              className={`cover-drop ${dragOver ? 'is-over' : ''} ${
                draft.design.cover.background_image ? 'has-image' : ''
              }`}
              onDragOver={(event) => {
                if (event.dataTransfer.types.includes('Files')) {
                  event.preventDefault();
                  setDragOver(true);
                }
              }}
              onDragLeave={() => setDragOver(false)}
              onDrop={onBackgroundDrop}
            >
              <input
                ref={fileInputRef}
                type="file"
                accept="image/png,image/jpeg,image/gif,image/webp,image/svg+xml"
                className="sr-only"
                onChange={(event) => {
                  const file = event.target.files?.[0];
                  // Se limpia para poder volver a elegir el mismo archivo.
                  event.target.value = '';
                  if (file) void importBackgroundFile(file);
                }}
              />
              <div className="cover-drop-thumb" aria-hidden>
                {previewImage ? (
                  <img src={previewImage} alt="" draggable={false} />
                ) : (
                  <ImagePlus size={20} />
                )}
              </div>
              <div className="cover-drop-text">
                <strong>
                  {draft.design.cover.background_image
                    ? 'Imagen de fondo lista'
                    : 'Imagen de fondo de la portada'}
                </strong>
                <small>
                  {imageBusy
                    ? 'Importando imagen…'
                    : 'Elige un archivo o arrástralo aquí. PNG, JPG, GIF, WebP o SVG.'}
                </small>
              </div>
              <div className="cover-drop-actions">
                <button
                  type="button"
                  className="btn btn-secondary btn-sm"
                  disabled={imageBusy}
                  onClick={() => fileInputRef.current?.click()}
                >
                  {imageBusy ? (
                    <LoaderCircle size={14} className="spin" />
                  ) : (
                    <ImagePlus size={14} />
                  )}
                  {draft.design.cover.background_image ? 'Cambiar imagen…' : 'Subir imagen…'}
                </button>
                {draft.design.cover.background_image && (
                  <button
                    type="button"
                    className="btn btn-ghost btn-sm"
                    disabled={imageBusy}
                    onClick={() => patchCoverConfig({ background_image: '' })}
                  >
                    Quitar imagen
                  </button>
                )}
              </div>
            </div>

            <div className="cover-layers-head">
              <span>Capas de texto</span>
              <span className="cover-layers-actions">
                {draft.design.cover.layers.length > 0 && (
                  <button type="button" className="text-action" onClick={() => patchCoverConfig({ layers: [] })}>
                    <RotateCcw size={12} /> Portada clásica
                  </button>
                )}
                <button type="button" className="text-action" onClick={addLayer}>
                  <Plus size={12} /> Añadir capa
                </button>
              </span>
            </div>
            {draft.design.cover.layers.length === 0 ? (
              <p className="cover-layers-empty">
                La portada usa la composición clásica generada con los datos del libro. Añade capas
                para personalizar título, autor y otros textos.
              </p>
            ) : (
              <div className="cover-layers">
                {draft.design.cover.layers.map((layer) => (
                  <div key={layer.id} className="cover-layer">
                    <div className="cover-layer-head">
                      <select value={layer.role} aria-label="Rol de la capa" onChange={(event) => updateLayer(layer.id, { role: event.target.value as CoverLayerRole })}>
                        {COVER_ROLES.map((role) => <option key={role} value={role}>{COVER_ROLE_LABEL[role]}</option>)}
                      </select>
                      <input className="cover-layer-text" value={layer.text} placeholder={layer.role === 'text' ? 'Texto…' : 'Vacío = dato del libro'} maxLength={300} onChange={(event) => updateLayer(layer.id, { text: event.target.value })} />
                      <button type="button" className="icon-btn" title="Quitar capa" aria-label="Quitar capa" onClick={() => removeLayer(layer.id)}>
                        <Trash2 size={13} />
                      </button>
                    </div>
                    <div className="cover-layer-controls">
                      <label className="cover-layer-field"><span>Y&nbsp;%</span><input type="number" min={0} max={100} value={Math.round(layer.y_percent)} onChange={(event) => updateLayer(layer.id, { y_percent: Number(event.target.value) })} /></label>
                      <label className="cover-layer-field"><span>pt</span><input type="number" min={4} max={200} step={0.5} value={layer.size_pt} onChange={(event) => updateLayer(layer.id, { size_pt: Number(event.target.value) })} /></label>
                      <span className="cover-layer-align">
                        {COVER_ALIGNMENTS.map((alignment) => (
                          <button key={alignment.id} type="button" className={`find-toggle ${layer.align === alignment.id ? 'is-active' : ''}`} aria-pressed={layer.align === alignment.id} onClick={() => updateLayer(layer.id, { align: alignment.id })}>
                            {alignment.label}
                          </button>
                        ))}
                      </span>
                      <label className="cover-layer-check"><input type="checkbox" checked={layer.bold} onChange={(event) => updateLayer(layer.id, { bold: event.target.checked })} /><span>N</span></label>
                      <label className="cover-layer-check"><input type="checkbox" checked={layer.italic} onChange={(event) => updateLayer(layer.id, { italic: event.target.checked })} /><span><i>I</i></span></label>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </section>
          <section className="design-section">
            <div className="design-section-title"><span>Citación</span><span>Estilo y referencias</span></div>
            <div className="form-grid two">
              <label className="field">
                <span className="field-label">Estilo de citación</span>
                <select value={citations.style} onChange={(event) => patchCitations({ style: event.target.value as CitationStyle })}>
                  {CITATION_STYLES.map((style) => <option key={style} value={style}>{CITATION_STYLE_LABEL[style]}</option>)}
                </select>
              </label>
            </div>
            <div className="design-check-row">
              <label className="design-check">
                <input type="checkbox" checked={citations.show_bibliography} onChange={(event) => patchCitations({ show_bibliography: event.target.checked })} />
                <span><strong>Incluir bibliografía final</strong><small>Sólo se listan las obras realmente citadas en el libro.</small></span>
              </label>
            </div>
          </section>
          {error && <div className="form-error" role="alert">{error}</div>}
        </div>

        <aside className="design-preview" aria-label="Vista previa de la portada">
          <span className="panel-kicker">Portada · vista previa</span>
          <BookCover
            className="design-cover-preview"
            book={{
              title: draft.book.title.trim() || 'Título del libro',
              subtitle: draft.book.subtitle,
              author: draft.book.author.trim() || 'Nombre del autor',
              publisher: draft.book.publisher,
              year: draft.book.year,
              cover_background: draft.design.cover.background,
              cover_layers: draft.design.cover.layers,
            }}
            palette={{ paper: cover.paper, ink: cover.ink, accent: cover.accent }}
            backgroundImage={previewImage}
          />
          <p>La vista previa refleja el fondo, las capas y la tipografía tal como saldrán en el PDF.</p>
        </aside>
      </form>
    </Modal>
  );
}

function NumberField({
  label,
  value,
  min,
  max,
  step,
  suffix,
  onChange,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  suffix: string;
  onChange: (value: number) => void;
}) {
  const [text, setText] = useState(String(value));

  useEffect(() => setText(String(value)), [value]);

  const change = (nextText: string) => {
    setText(nextText);
    if (!nextText || nextText === '-' || nextText.endsWith('.')) return;
    const parsed = Number(nextText);
    if (Number.isFinite(parsed)) onChange(parsed);
  };

  const finish = () => {
    const parsed = Number(text);
    const next = Number.isFinite(parsed) ? Math.min(max, Math.max(min, parsed)) : value;
    setText(String(next));
    onChange(next);
  };

  return (
    <label className="field">
      <span className="field-label">{label}</span>
      <span className="design-number-input"><input type="number" value={text} min={min} max={max} step={step} onChange={(event) => change(event.target.value)} onBlur={finish} /><small>{suffix}</small></span>
    </label>
  );
}
