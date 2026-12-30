// Tipos compartidos con el núcleo Rust (signatura-core).
// Los nombres de campo coinciden con la serialización serde (snake_case)
// para que no haya traducciones silenciosas entre capas.

export type NodeKind =
  | 'part'
  | 'chapter'
  | 'scene'
  | 'appendix'
  | 'cover'
  | 'copyright'
  | 'dedication'
  | 'epigraph'
  | 'preface'
  | 'toc';

export interface OutlineNode {
  id: string;
  title: string;
  kind: NodeKind;
  children: OutlineNode[];
  notes: string;
  include_in_export: boolean;
}

export interface Outline {
  version: number;
  nodes: OutlineNode[];
}

export interface ProseMark {
  type: string;
  attrs?: Record<string, unknown>;
}

export interface ProseNode {
  type: string;
  attrs?: Record<string, unknown>;
  content?: ProseNode[];
  marks?: ProseMark[];
  text?: string;
}

export interface ProseDoc {
  type: 'doc';
  content: ProseNode[];
}

export interface DocStats {
  words: number;
  characters: number;
  characters_no_spaces: number;
  paragraphs: number;
  reading_minutes: number;
}

export type PageSize =
  | 'letter'
  | 'a4'
  | 'a5'
  | 'half_letter'
  | 'kdp5x8'
  | 'kdp5_25x8'
  | 'kdp5_5x8_5'
  | 'kdp6x9'
  | 'kdp7x10'
  | 'custom';

export type TextAlign = 'left' | 'center';
export type HeaderMode = 'blank' | 'book_title' | 'chapter_title';
export type CoverBackground = 'paper' | 'ink' | 'oxblood' | 'forest' | 'slate';

export interface PageConfig {
  size: PageSize;
  custom_width_mm: number;
  custom_height_mm: number;
  margin_top_mm: number;
  margin_bottom_mm: number;
  margin_inside_mm: number;
  margin_outside_mm: number;
  gutter_mm: number;
  mirror_margins: boolean;
}

export interface TypographyConfig {
  body_font: string;
  heading_font: string;
  mono_font: string;
  body_size_pt: number;
  line_height: number;
  paragraph_spacing_em: number;
  first_line_indent_em: number;
  justify: boolean;
  hyphenate: boolean;
  chapter_title_align: TextAlign;
}

export interface HeaderFooterConfig {
  show_header: boolean;
  even_header: HeaderMode;
  odd_header: HeaderMode;
  show_page_number: boolean;
  roman_preliminaries: boolean;
  restart_page_at_body: boolean;
  hide_chapter_first_page: boolean;
}

export type CoverAlign = 'left' | 'center' | 'right';
export type CoverLayerRole =
  | 'text'
  | 'title'
  | 'subtitle'
  | 'author'
  | 'publisher'
  | 'year';

export interface CoverLayer {
  id: string;
  role: CoverLayerRole;
  /** Texto explícito; si está vacío y hay rol, se toma del libro. */
  text: string;
  /** Posición vertical como porcentaje de la altura de la página (0–100). */
  y_percent: number;
  align: CoverAlign;
  size_pt: number;
  /** Fuente de la capa; vacía usa la fuente de títulos del libro. */
  font: string;
  /** Color en hex; vacío usa la tinta de la portada. */
  color: string;
  bold: boolean;
  italic: boolean;
}

export interface CoverConfig {
  background: CoverBackground;
  /** Imagen de fondo (ruta relativa en assets/); vacía usa el color sólido. */
  background_image: string;
  /** Capas personalizadas; vacías usan la composición editorial clásica. */
  layers: CoverLayer[];
}

export const COVER_ROLE_LABEL: Record<CoverLayerRole, string> = {
  text: 'Texto libre',
  title: 'Título',
  subtitle: 'Subtítulo',
  author: 'Autor',
  publisher: 'Editorial',
  year: 'Año',
};

export const COVER_ALIGNMENTS: { id: CoverAlign; label: string }[] = [
  { id: 'left', label: 'Izquierda' },
  { id: 'center', label: 'Centro' },
  { id: 'right', label: 'Derecha' },
];

export type CitationStyle = 'apa7' | 'mla' | 'chicago' | 'ieee' | 'vancouver';

export interface CitationsConfig {
  style: CitationStyle;
  /** Incluye la sección de referencias al final del libro. */
  show_bibliography: boolean;
}

export const CITATION_STYLE_LABEL: Record<CitationStyle, string> = {
  apa7: 'APA 7',
  mla: 'MLA',
  chicago: 'Chicago (autor-fecha)',
  ieee: 'IEEE',
  vancouver: 'Vancouver',
};

export interface DesignConfig {
  page: PageConfig;
  typography: TypographyConfig;
  header_footer: HeaderFooterConfig;
  cover: CoverConfig;
  citations: CitationsConfig;
}

export interface BookMeta {
  title: string;
  subtitle: string;
  author: string;
  publisher: string;
  year: number;
  language: string;
  isbn: string;
  description: string;
}

export interface ProjectInfo {
  schema_version: number;
  id: string;
  template_id: string;
  created_at: string;
  updated_at: string;
  outline_file: string;
  chapters_dir: string;
}

export interface ProjectFile {
  project: ProjectInfo;
  book: BookMeta;
  design: DesignConfig;
}

export interface ProjectPayload {
  root: string;
  folder_name: string;
  meta: ProjectFile;
  outline: Outline;
  documents: Record<string, ProseDoc>;
  research: ResearchCard[];
  references: Reference[];
  fonts: string[];
}

// ---------------------------------------------------------------------------
// Investigación y fichas
// ---------------------------------------------------------------------------

export type ResearchKind = 'character' | 'location' | 'timeline' | 'note';

export interface ResearchEvent {
  id: string;
  /** Momento del suceso: fecha ISO o texto libre. */
  when: string;
  title: string;
  description: string;
}

export interface ResearchCard {
  id: string;
  kind: ResearchKind;
  title: string;
  body: string;
  tags: string[];
  /** Ids de nodos del árbol a los que se vincula la ficha (opcional). */
  links: string[];
  events: ResearchEvent[];
  created_at: string;
  updated_at: string;
}

export interface TemplateInfo {
  id: string;
  name: string;
  tagline: string;
  description: string;
  swatch_paper: string;
  swatch_ink: string;
  swatch_accent: string;
  serif: boolean;
  page_size_label: string;
  body_font: string;
}

/** Resultado de importar una imagen al `assets/` del libro. */
export interface ImportedAsset {
  path: string;
  name: string;
  bytes: number;
}

export interface PreviewPage {
  number: number;
  data_url: string;
  width: number;
  height: number;
}

export interface PreviewResult {
  pages: PreviewPage[];
  total_pages: number;
  truncated: boolean;
  warnings: string[];
  compile_ms: number;
}

export interface ExportOutcome {
  path: string;
  pages: number;
  bytes: number;
  warnings: string[];
  compileMs: number;
}

export interface RecentProject {
  path: string;
  title: string;
  author: string;
  folder_name: string;
  template_id: string;
  opened_at: string;
}

/** Resumen ligero de un libro en disco para la estantería de inicio. */
export interface ProjectSummary {
  root: string;
  folder_name: string;
  title: string;
  subtitle: string;
  author: string;
  publisher: string;
  year: number;
  template_id: string;
  updated_at: string;
  words: number;
  chapters: number;
  scenes: number;
  excerpt: string;
  cover_background: CoverBackground;
  cover_background_image: string;
  /** Imagen de fondo ya codificada como data URL (lista para la miniatura). */
  cover_image: string;
  cover_layers: CoverLayer[];
}

/** Resultado de resumir un libro: resumen o error legible. */
export interface ProjectSummaryEntry {
  path: string;
  summary: ProjectSummary | null;
  error: string | null;
}

export interface SearchHit {
  node: OutlineNode;
  path: string[];
  snippet: string;
  where: 'title' | 'text' | 'notes';
}

// ---------------------------------------------------------------------------
// Ayudas de dominio compartidas por la interfaz
// ---------------------------------------------------------------------------

export const KIND_LABEL: Record<NodeKind, string> = {
  part: 'Parte',
  chapter: 'Capítulo',
  scene: 'Escena',
  appendix: 'Apéndice',
  cover: 'Portada',
  copyright: 'Créditos',
  dedication: 'Dedicatoria',
  epigraph: 'Epígrafe',
  preface: 'Prefacio',
  toc: 'Índice',
};

export const KIND_DEFAULT_TITLE: Record<NodeKind, string> = {
  part: 'Parte',
  chapter: 'Capítulo',
  scene: '',
  appendix: 'Apéndice',
  cover: 'Portada',
  copyright: 'Créditos',
  dedication: 'Dedicatoria',
  epigraph: 'Epígrafe',
  preface: 'Prefacio',
  toc: 'Índice',
};

export function isContainer(kind: NodeKind): boolean {
  return kind === 'part';
}

export function isGenerated(kind: NodeKind): boolean {
  return kind === 'cover' || kind === 'toc';
}

export function hasDocument(kind: NodeKind): boolean {
  return !isContainer(kind) && !isGenerated(kind);
}

export function isBodyKind(kind: NodeKind): boolean {
  return kind === 'part' || kind === 'chapter' || kind === 'scene' || kind === 'appendix';
}

/** Reglas de anidación (espejo de `NodeKind::allowed_under` en Rust). */
export function allowedUnder(kind: NodeKind, parent: NodeKind | null): boolean {
  switch (kind) {
    case 'part':
      return parent === null;
    case 'chapter':
      return parent === null || parent === 'part';
    case 'scene':
      return parent === null || parent === 'part' || parent === 'chapter';
    default:
      return parent === null;
  }
}

/** Tipos que se pueden añadir dentro de un padre dado, en orden editorial. */
export function allowedChildren(parent: NodeKind | null): NodeKind[] {
  if (parent === null) {
    return [
      'part',
      'chapter',
      'scene',
      'appendix',
      'preface',
      'dedication',
      'epigraph',
      'copyright',
    ];
  }
  if (parent === 'part') return ['chapter', 'scene'];
  if (parent === 'chapter') return ['scene'];
  return [];
}

export function uiTitle(node: OutlineNode): string {
  const trimmed = node.title.trim();
  if (trimmed) return trimmed;
  return node.kind === 'scene' ? 'Escena sin título' : KIND_LABEL[node.kind];
}

export const RESEARCH_KIND_LABEL: Record<ResearchKind, string> = {
  character: 'Personaje',
  location: 'Lugar',
  timeline: 'Línea de tiempo',
  note: 'Nota',
};

export const RESEARCH_KINDS: ResearchKind[] = ['character', 'location', 'timeline', 'note'];

/** Título visible de una ficha (las notas vacías muestran su etiqueta). */
export function researchTitle(card: ResearchCard): string {
  const trimmed = card.title.trim();
  return trimmed || RESEARCH_KIND_LABEL[card.kind];
}

// ---------------------------------------------------------------------------
// Bibliografía y referencias
// ---------------------------------------------------------------------------

export type ReferenceKind =
  | 'book'
  | 'book_chapter'
  | 'article'
  | 'thesis'
  | 'report'
  | 'web'
  | 'manuscript'
  | 'other';

export interface ReferenceAuthor {
  given: string;
  family: string;
}

export interface Reference {
  id: string;
  kind: ReferenceKind;
  /** Clave de cita corta para insertar `@clave` en el texto. */
  cite_key: string;
  title: string;
  authors: ReferenceAuthor[];
  year: string;
  journal: string;
  publisher: string;
  volume: string;
  issue: string;
  pages: string;
  edition: string;
  url: string;
  accessed: string;
  institution: string;
  doi: string;
  note: string;
}

export const REFERENCE_KIND_LABEL: Record<ReferenceKind, string> = {
  book: 'Libro',
  book_chapter: 'Capítulo de libro',
  article: 'Artículo',
  thesis: 'Tesis',
  report: 'Informe',
  web: 'Web',
  manuscript: 'Manuscrito',
  other: 'Otro',
};

export const REFERENCE_KINDS: ReferenceKind[] = [
  'book',
  'book_chapter',
  'article',
  'thesis',
  'report',
  'web',
  'manuscript',
  'other',
];

/** Título visible de una fuente (título o clave de cita). */
export function referenceTitle(reference: Reference): string {
  const trimmed = reference.title.trim();
  if (trimmed) return trimmed;
  return reference.cite_key.trim() || REFERENCE_KIND_LABEL[reference.kind];
}
