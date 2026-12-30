import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type ClipboardEvent as ReactClipboardEvent,
  type DragEvent as ReactDragEvent,
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactNode,
} from 'react';
import { open, save } from '@tauri-apps/plugin-dialog';
import { EditorContent, useEditor, type Editor } from '@tiptap/react';
import StarterKit from '@tiptap/starter-kit';
import { Placeholder } from '@tiptap/extensions';
import { TextAlign } from '@tiptap/extension-text-align';
import { TableKit } from '@tiptap/extension-table';
import {
  ArrowDown,
  ArrowUp,
  Bold,
  BookOpen,
  Code,
  Columns3,
  EyeOff,
  ImagePlus,
  Italic,
  Link2,
  List,
  ListEnd,
  ListOrdered,
  Minus,
  Quote,
  Redo2,
  Rows3,
  Search,
  Strikethrough,
  Superscript,
  Table2,
  Trash2,
  Undo2,
  Unlink,
  X,
} from 'lucide-react';
import { api, errorMessage } from '../api';
import type {
  DocStats,
  Outline,
  OutlineNode,
  ProjectFile,
  ProseDoc,
  Reference,
} from '../types';
import { KIND_LABEL, hasDocument, referenceTitle } from '../types';
import { formatNumber } from '../lib/stats';
import { NoteReference } from '../lib/noteReference';
import { Citation } from '../lib/citation';
import {
  countNotesUpTo,
  findNotePosition,
  type NoteKind,
  type NoteReferenceInfo,
} from '../lib/notes';
import { SignaturaImage } from '../lib/signaturaImage';
import {
  fileToDataUrl,
  IMAGE_EXTENSIONS,
  isImageFile,
  type ImageAlign,
  type ImageAttrs,
  type ImageEditInfo,
} from '../lib/images';
import { SmartTypography, type SmartQuotesOption } from '../lib/smartTypography';
import { useToast } from './Toasts';

// ---------------------------------------------------------------------------
// Tipos de utilidades del editor
// ---------------------------------------------------------------------------

interface EditorPaneProps {
  node: OutlineNode;
  document: ProseDoc | undefined;
  stats: DocStats;
  bookWords: number;
  meta: ProjectFile;
  outline: Outline;
  references: Reference[];
  zen: boolean;
  typewriter: boolean;
  highlightActive: boolean;
  dimOpacity: number;
  typewriterOffset: number;
  spellcheck: boolean;
  spellcheckLanguage: string;
  smartQuotes: SmartQuotesOption;
  smartEllipsis: boolean;
  smartDash: boolean;
  onToggleTypewriter: () => void;
  onToggleHighlight: () => void;
  onDocChange: (id: string, doc: ProseDoc) => void;
  onTitleChange: (id: string, title: string) => void;
  onOpenDesign: () => void;
  onAddChild: (parentId: string) => void;
}

interface FindMatch {
  from: number;
  to: number;
  replaced: string;
}

const EMPTY_DOC: ProseDoc = {
  type: 'doc',
  content: [{ type: 'paragraph' }],
};

// ---------------------------------------------------------------------------
// Contenedor del panel central: cabecera + documento o página estática
// ---------------------------------------------------------------------------

export function EditorPane(props: EditorPaneProps) {
  const { node, stats, zen, onTitleChange, meta, outline, onOpenDesign, onAddChild } = props;
  const editable = hasDocument(node.kind);
  const titleEditable = node.kind !== 'cover' && node.kind !== 'toc';

  return (
    <section className={`editor-pane ${zen ? 'is-zen' : ''}`} aria-label="Editor">
      {!zen && (
        <header className="editor-header">
          <div className="editor-heading-row">
            <span className={`kind-chip kind-${node.kind}`}>{KIND_LABEL[node.kind]}</span>
            {titleEditable ? (
              <input
                className="editor-title-input"
                value={node.title}
                onChange={(event) => onTitleChange(node.id, event.target.value)}
                placeholder={node.kind === 'scene' ? 'Escena sin título' : KIND_LABEL[node.kind]}
                maxLength={200}
                spellCheck={false}
                aria-label="Título del documento"
              />
            ) : (
              <h1 className="editor-title-static">{node.title || KIND_LABEL[node.kind]}</h1>
            )}
          </div>
          <div className="editor-head-side">
            {!node.include_in_export && (
              <span className="excluded-chip" title="No se incluirá al exportar el libro">
                <EyeOff size={12} /> Excluido
              </span>
            )}
            {editable && (
              <span className="editor-head-stats">
                {formatNumber(stats.words)} palabras
                {stats.reading_minutes > 0 && ` · ${stats.reading_minutes} min`}
              </span>
            )}
          </div>
        </header>
      )}

      {editable ? (
        <RichDocument key={node.id} {...props} />
      ) : (
        <StaticPane
          node={node}
          meta={meta}
          outline={outline}
          onOpenDesign={onOpenDesign}
          onAddChild={onAddChild}
        />
      )}
    </section>
  );
}

// ---------------------------------------------------------------------------
// Páginas no editables: portada generada, índice y portadilla de parte
// ---------------------------------------------------------------------------

function coverColors(background: string): { paper: string; ink: string; accent: string } {
  switch (background) {
    case 'paper':
      return { paper: '#f2ecdf', ink: '#27231e', accent: '#8b4a32' };
    case 'oxblood':
      return { paper: '#4a211b', ink: '#f4e9dc', accent: '#d9b38c' };
    case 'forest':
      return { paper: '#1f332c', ink: '#f0eadc', accent: '#cbb27a' };
    case 'slate':
      return { paper: '#1f2833', ink: '#eef0f2', accent: '#c7a576' };
    default:
      return { paper: '#1c2220', ink: '#f1ebdf', accent: '#c8a27c' };
  }
}

function StaticPane({
  node,
  meta,
  outline,
  onOpenDesign,
  onAddChild,
}: {
  node: OutlineNode;
  meta: ProjectFile;
  outline: Outline;
  onOpenDesign: () => void;
  onAddChild: (parentId: string) => void;
}) {
  const toast = useToast();

  const exportCover = async (format: 'pdf' | 'png') => {
    try {
      const path = await save({
        title: format === 'pdf' ? 'Exportar portada a PDF' : 'Exportar portada a PNG',
        defaultPath: `portada.${format}`,
        filters: [{ name: format.toUpperCase(), extensions: [format] }],
      });
      if (!path) return;
      const saved =
        format === 'pdf' ? await api.exportCoverPdf(path) : await api.exportCoverPng(path);
      toast.push('success', `Portada exportada · ${saved}`);
    } catch (error) {
      toast.push('error', `No se pudo exportar la portada: ${errorMessage(error)}`);
    }
  };

  if (node.kind === 'part') {
    return (
      <div className="static-pane">
        <div className="part-card">
          <span className="static-kicker">Parte</span>
          <span className="part-card-rule" />
          <h2>{node.title.trim() || 'Primera parte'}</h2>
          <p>
            Las partes agrupan capítulos y se componen como una portadilla a página nueva. No
            llevan texto propio: escribe dentro de sus capítulos o escenas.
          </p>
          {node.children.length === 0 && (
            <button
              type="button"
              className="btn btn-secondary"
              onClick={() => onAddChild(node.id)}
            >
              Añadir un capítulo a esta parte
            </button>
          )}
        </div>
      </div>
    );
  }

  if (node.kind === 'cover') {
    const colors = coverColors(meta.design.cover.background);
    const book = meta.book;
    return (
      <div className="static-pane">
        <div className="static-copy">
          <span className="static-kicker">Elemento generado</span>
          <h2>Portada</h2>
          <p>
            Signatura compone la portada a página completa con los datos del libro, el sello
            editorial y el color de fondo elegido. Cambia el título, el autor o el estilo y se
            actualizará sola en la vista previa.
          </p>
          <div className="static-actions">
            <button type="button" className="btn btn-secondary" onClick={onOpenDesign}>
              Ajustar portada y datos
            </button>
            <button type="button" className="btn btn-secondary" onClick={() => void exportCover('pdf')}>
              Exportar PDF
            </button>
            <button type="button" className="btn btn-secondary" onClick={() => void exportCover('png')}>
              Exportar PNG
            </button>
          </div>
          <p className="static-note">
            Personaliza el fondo (color o imagen) y las capas de texto desde «Ajustar portada y
            datos». La portada se compone sola en la vista previa y en el PDF.
          </p>
        </div>
        <div
          className="cover-mock"
          style={{ background: colors.paper, color: colors.ink }}
          aria-label="Vista aproximada de la portada"
        >
          <div className="cover-mock-inner">
            {book.publisher.trim() && (
              <span className="cover-mock-publisher" style={{ color: colors.accent }}>
                {book.publisher.trim().toUpperCase()}
              </span>
            )}
            <div className="cover-mock-center">
              <span className="cover-mock-title">{book.title || 'Libro sin título'}</span>
              {book.subtitle.trim() && (
                <>
                  <span className="cover-mock-rule" style={{ background: colors.accent }} />
                  <span className="cover-mock-subtitle">{book.subtitle.trim()}</span>
                </>
              )}
            </div>
            <div className="cover-mock-bottom">
              <span className="cover-mock-rule small" style={{ background: colors.accent }} />
              <span className="cover-mock-author">{(book.author || 'Anónimo').toUpperCase()}</span>
              {book.year > 0 && (
                <span className="cover-mock-year" style={{ color: colors.accent }}>
                  {book.year}
                </span>
              )}
            </div>
          </div>
        </div>
      </div>
    );
  }

  if (node.kind === 'toc') {
    return <TocPreview outline={outline} />;
  }

  return null;
}

function TocPreview({ outline }: { outline: Outline }) {
  const entries = useMemo(() => {
    const items: { id: string; title: string; depth: number }[] = [];
    const rec = (nodes: OutlineNode[], depth: number, included: boolean) => {
      for (const node of nodes) {
        const inc = included && node.include_in_export;
        if (!inc) continue;
        const heading =
          node.kind === 'part' ||
          node.kind === 'chapter' ||
          node.kind === 'appendix' ||
          node.kind === 'preface' ||
          (node.kind === 'scene' && depth === 0 && node.title.trim() !== '');
        if (heading) {
          const title = node.title.trim() || KIND_LABEL[node.kind];
          items.push({ id: node.id, title, depth: Math.min(depth, 2) });
        }
        rec(node.children, depth + 1, inc);
      }
    };
    rec(outline.nodes, 0, true);
    return items.slice(0, 24);
  }, [outline]);

  const shown = entries.filter((entry) => entry.title !== 'Índice');
  return (
    <div className="static-pane">
      <div className="toc-card">
        <span className="static-kicker">Elemento generado</span>
        <h2>Índice</h2>
        <p className="toc-card-copy">
          Se compone automáticamente con las partes, capítulos, apéndices y títulos internos
          (niveles 1 a 3) que estén incluidos en la exportación. Los números de página se
          calculan al componer el libro.
        </p>
        {shown.length === 0 ? (
          <p className="toc-card-empty">Aún no hay títulos que indexar.</p>
        ) : (
          <ol className="toc-preview-list">
            {shown.map((entry) => (
              <li
                key={entry.id}
                className={`toc-preview-item depth-${entry.depth}`}
                style={{ paddingLeft: `${entry.depth * 18}px` }}
              >
                <span>{entry.title}</span>
                <span className="toc-dots" />
                <span className="toc-page">—</span>
              </li>
            ))}
          </ol>
        )}
        {entries.length >= 24 && (
          <p className="toc-card-empty">Y más entradas que aparecerán en el libro compuesto…</p>
        )}
      </div>
    </div>
  );
}

// ---------------------------------------------------------------------------
// Editor enriquecido (TipTap / ProseMirror)
// ---------------------------------------------------------------------------

function ToolButton({
  title,
  active = false,
  disabled = false,
  onClick,
  children,
}: {
  title: string;
  active?: boolean;
  disabled?: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      className={`tool-btn ${active ? 'is-active' : ''}`}
      title={title}
      aria-label={title}
      aria-pressed={active}
      disabled={disabled}
      onMouseDown={(event) => event.preventDefault()}
      onClick={onClick}
    >
      {children}
    </button>
  );
}

function RichDocument({
  node,
  document,
  stats,
  bookWords,
  references,
  zen,
  typewriter,
  highlightActive,
  dimOpacity,
  typewriterOffset,
  spellcheck,
  spellcheckLanguage,
  smartQuotes,
  smartEllipsis,
  smartDash,
  onToggleTypewriter,
  onToggleHighlight,
  onDocChange,
  onOpenDesign: _onOpenDesign,
  onAddChild: _onAddChild,
  ...rest
}: EditorPaneProps) {
  // Evitamos avisos de variables no usadas en este nivel.
  void _onOpenDesign;
  void _onAddChild;
  void rest;
  const toast = useToast();
  const onChangeRef = useRef(onDocChange);
  onChangeRef.current = onDocChange;
  const scrollRef = useRef<HTMLDivElement>(null);
  const linkInputRef = useRef<HTMLInputElement>(null);
  const activeParagraphRef = useRef<HTMLElement | null>(null);
  const rafRef = useRef<number | null>(null);
  const activeMatchRef = useRef<number | null>(null);
  const typewriterRef = useRef(typewriter);
  typewriterRef.current = typewriter;
  const highlightRef = useRef(highlightActive);
  highlightRef.current = highlightActive;
  // Ajustes leídos en vivo por la tipografía inteligente y el typewriter.
  const smartStateRef = useRef({ quotes: smartQuotes, ellipsis: smartEllipsis, dash: smartDash });
  smartStateRef.current = { quotes: smartQuotes, ellipsis: smartEllipsis, dash: smartDash };
  const typewriterOffsetRef = useRef(typewriterOffset);
  typewriterOffsetRef.current = typewriterOffset;

  const [, setTick] = useState(0);
  const rerender = useCallback(() => setTick((value) => value + 1), []);

  const [linkOpen, setLinkOpen] = useState(false);
  const [linkUrl, setLinkUrl] = useState('');

  const [findOpen, setFindOpen] = useState(false);
  const [findText, setFindText] = useState('');
  const [replaceText, setReplaceText] = useState('');
  const [useRegex, setUseRegex] = useState(false);
  const [caseSensitive, setCaseSensitive] = useState(false);
  const [findMessage, setFindMessage] = useState('');
  const findInputRef = useRef<HTMLInputElement>(null);

  // ------------------------------------------------------------------
  // Notas al pie y finales (panel contextual)
  // ------------------------------------------------------------------

  const [noteEdit, setNoteEdit] = useState<NoteReferenceInfo | null>(null);
  const noteInputRef = useRef<HTMLTextAreaElement>(null);
  // Referencia estable para que la extensión abra el panel sin recrear el editor.
  const openNotePanelRef = useRef<(note: NoteReferenceInfo) => void>(() => undefined);
  openNotePanelRef.current = (note: NoteReferenceInfo) => {
    setNoteEdit(note);
    setLinkOpen(false);
    requestAnimationFrame(() => {
      noteInputRef.current?.focus();
      noteInputRef.current?.select();
    });
  };

  // ------------------------------------------------------------------
  // Imágenes del libro (panel contextual + arrastre/portapapeles)
  // ------------------------------------------------------------------

  const [imageEdit, setImageEdit] = useState<ImageEditInfo | null>(null);
  const openImageEditorRef = useRef<(image: ImageEditInfo) => void>(() => undefined);
  openImageEditorRef.current = (image: ImageEditInfo) => {
    setImageEdit(image);
    setNoteEdit(null);
    setLinkOpen(false);
  };

  // ------------------------------------------------------------------
  // Citas bibliográficas (selector desde la biblioteca)
  // ------------------------------------------------------------------

  const [citationOpen, setCitationOpen] = useState(false);
  const [citationQuery, setCitationQuery] = useState('');
  const citationInputRef = useRef<HTMLInputElement>(null);

  const openCitationPicker = useCallback(() => {
    setCitationOpen((current) => {
      const next = !current;
      if (next) {
        setNoteEdit(null);
        setImageEdit(null);
        setLinkOpen(false);
        requestAnimationFrame(() => citationInputRef.current?.focus());
      }
      return next;
    });
  }, []);

  const insertCitation = (key: string) => {
    if (!editor || !key) return;
    editor.chain().focus().insertContent({ type: 'citation', attrs: { key } }).run();
    setCitationOpen(false);
    setCitationQuery('');
  };

  const citationMatches = useMemo(() => {
    const folded = citationQuery.trim().toLowerCase();
    if (!folded) return references;
    return references.filter((reference) =>
      [
        reference.title,
        reference.cite_key,
        reference.year,
        ...reference.authors.map((author) => `${author.family} ${author.given}`),
      ]
        .join(' ')
        .toLowerCase()
        .includes(folded),
    );
  }, [references, citationQuery]);

  const placeholder = useMemo(() => {
    if (node.kind === 'scene') return 'Escribe la escena…';
    if (node.kind === 'chapter') return 'Empieza a escribir el capítulo…';
    if (node.kind === 'appendix') return 'Contenido del apéndice…';
    if (node.kind === 'copyright') return 'Texto de créditos y derechos…';
    return 'Empieza a escribir…';
  }, [node.kind]);

  const extensions = useMemo(
    () => [
      StarterKit.configure({
        heading: { levels: [1, 2, 3] },
        link: { openOnClick: false, autolink: true, linkOnPaste: true },
        horizontalRule: {},
      }),
      Placeholder.configure({ placeholder }),
      TextAlign.configure({ types: ['heading', 'paragraph'] }),
      TableKit.configure({ table: { resizable: false } }),
      NoteReference.configure({
        onOpen: (note) => openNotePanelRef.current(note),
      }),
      SignaturaImage.configure({
        onEdit: (image) => openImageEditorRef.current(image),
      }),
      Citation,
      SmartTypography.configure({
        getState: () => smartStateRef.current,
      }),
    ],
    [placeholder],
  );

  const editor = useEditor({
    extensions,
    content: document ?? EMPTY_DOC,
    immediatelyRender: false,
    shouldRerenderOnTransaction: false,
    editorProps: {
      attributes: {
        class: 'tiptap-editor',
        spellcheck: spellcheck ? 'true' : 'false',
        lang: spellcheckLanguage,
      },
    },
    onUpdate: ({ editor: current }) => {
      const id = node.id;
      onChangeRef.current(id, current.getJSON() as ProseDoc);
    },
  });

  // ------------------------------------------------------------------
  // Resaltado del párrafo activo y desplazamiento typewriter
  // ------------------------------------------------------------------

  const updateActiveParagraph = useCallback(() => {
    if (!editor) return;
    if (activeParagraphRef.current) {
      activeParagraphRef.current.classList.remove('is-active');
      activeParagraphRef.current = null;
    }
    if (!highlightRef.current) return;
    try {
      const { from } = editor.state.selection;
      const domPos = editor.view.domAtPos(from);
      let element: HTMLElement | null =
        domPos.node.nodeType === Node.ELEMENT_NODE
          ? (domPos.node as HTMLElement)
          : domPos.node.parentElement;
      const root = editor.view.dom;
      while (element && element.parentElement !== root) {
        element = element.parentElement;
      }
      if (element && root.contains(element)) {
        element.classList.add('is-active');
        activeParagraphRef.current = element;
      }
    } catch {
      /* posición transitoria durante una transacción */
    }
  }, [editor]);

  const scrollTypewriter = useCallback(() => {
    if (!editor || !typewriterRef.current || !editor.isFocused) return;
    const container = scrollRef.current;
    if (!container) return;
    try {
      const coords = editor.view.coordsAtPos(editor.state.selection.head);
      const rect = container.getBoundingClientRect();
      const targetY = rect.top + container.clientHeight * typewriterOffsetRef.current;
      const delta = coords.top - targetY;
      if (Math.abs(delta) > 28) {
        container.scrollTop += delta;
      }
    } catch {
      /* ignorar posiciones fuera de vista */
    }
  }, [editor]);

  useEffect(() => {
    if (!editor) return;
    const schedule = () => {
      if (rafRef.current !== null) return;
      rafRef.current = requestAnimationFrame(() => {
        rafRef.current = null;
        updateActiveParagraph();
        scrollTypewriter();
      });
    };
    editor.on('transaction', rerender);
    editor.on('transaction', schedule);
    editor.on('focus', schedule);
    schedule();
    return () => {
      editor.off('transaction', rerender);
      editor.off('transaction', schedule);
      editor.off('focus', schedule);
      if (rafRef.current !== null) {
        cancelAnimationFrame(rafRef.current);
        rafRef.current = null;
      }
    };
  }, [editor, rerender, scheduleSafely(updateActiveParagraph, scrollTypewriter)]);

  // Si se activa o desactiva el resaltado, actualizamos de inmediato.
  useEffect(() => {
    updateActiveParagraph();
    if (highlightActive) {
      requestAnimationFrame(() => updateActiveParagraph());
    }
  }, [highlightActive, updateActiveParagraph]);

  // El corrector y el idioma se aplican en vivo sin recrear el editor.
  useEffect(() => {
    if (!editor) return;
    editor.view.dom.setAttribute('spellcheck', spellcheck ? 'true' : 'false');
    editor.view.dom.setAttribute('lang', spellcheckLanguage);
  }, [editor, spellcheck, spellcheckLanguage]);

  // ------------------------------------------------------------------
  // Enlaces (Ctrl/⌘ + K)
  // ------------------------------------------------------------------

  const openLinkPopover = useCallback(() => {
    if (!editor) return;
    const active = editor.isActive('link');
    const { empty } = editor.state.selection;
    if (empty && !active) {
      toast.push('info', 'Selecciona el texto que quieres enlazar.');
      return;
    }
    const previous = active ? String(editor.getAttributes('link').href ?? '') : '';
    setLinkUrl(previous);
    setLinkOpen(true);
    requestAnimationFrame(() => {
      linkInputRef.current?.focus();
      linkInputRef.current?.select();
    });
  }, [editor, toast]);

  const normaliseUrl = (raw: string): string => {
    const value = raw.trim();
    if (!value) return '';
    if (/^(https?:|mailto:|tel:|#|\/)/i.test(value)) return value;
    if (value.startsWith('//')) return `https:${value}`;
    return `https://${value}`;
  };

  const applyLink = () => {
    if (!editor) return;
    const href = normaliseUrl(linkUrl);
    if (!href) {
      editor.chain().focus().extendMarkRange('link').unsetLink().run();
    } else {
      editor.chain().focus().extendMarkRange('link').setLink({ href }).run();
    }
    setLinkOpen(false);
  };

  const removeLink = () => {
    if (!editor) return;
    editor.chain().focus().extendMarkRange('link').unsetLink().run();
    setLinkOpen(false);
  };

  // ------------------------------------------------------------------
  // Acciones de notas: insertar, editar el cuerpo y eliminar
  // ------------------------------------------------------------------

  const insertNote = (kind: NoteKind) => {
    if (!editor) return;
    const id = `nota-${Math.random().toString(36).slice(2, 10)}${Date.now().toString(36)}`;
    editor
      .chain()
      .focus()
      .insertContent({ type: 'noteReference', attrs: { id, kind, body: '' } })
      .run();
    const pos = findNotePosition(editor, id);
    if (pos !== null) {
      openNotePanelRef.current({ id, kind, body: '', pos, index: countNotesUpTo(editor, pos, kind) });
    }
  };

  /** Escribe el cuerpo de la nota directamente en el nodo del documento. */
  const applyNoteBody = (id: string, body: string) => {
    if (!editor) return;
    const pos = findNotePosition(editor, id);
    if (pos === null) return;
    const node = editor.state.doc.nodeAt(pos);
    if (!node) return;
    editor.view.dispatch(
      editor.state.tr.setNodeMarkup(pos, undefined, { ...node.attrs, body }),
    );
  };

  const deleteNote = (id: string) => {
    if (!editor) return;
    const pos = findNotePosition(editor, id);
    if (pos === null) return;
    editor.chain().focus().deleteRange({ from: pos, to: pos + 1 }).run();
    setNoteEdit(null);
  };

  const closeNotePanel = () => {
    setNoteEdit(null);
    editor?.commands.focus();
  };

  // Si la nota se borra desde el documento (p. ej. con Supr.), el panel se cierra
  // y su posición se sincroniza cuando el documento cambia de tamaño.
  useEffect(() => {
    if (!editor || !noteEdit) return;
    const sync = () => {
      const pos = findNotePosition(editor, noteEdit.id);
      if (pos === null) {
        setNoteEdit(null);
      } else if (pos !== noteEdit.pos) {
        setNoteEdit({ ...noteEdit, pos });
      }
    };
    editor.on('transaction', sync);
    return () => {
      editor.off('transaction', sync);
    };
  }, [editor, noteEdit]);

  // ------------------------------------------------------------------
  // Acciones de imágenes: insertar, ajustar y eliminar
  // ------------------------------------------------------------------

  const insertImageNode = (src: string, alt: string, at?: number) => {
    if (!editor) return;
    editor
      .chain()
      .focus()
      .insertContentAt(at ?? editor.state.selection.from, {
        type: 'image',
        attrs: { src, alt, caption: '', align: 'center', width: 100 },
      })
      .run();
  };

  const insertImageFromPicker = async () => {
    if (!editor) return;
    try {
      const selected = await open({
        title: 'Insertar imagen del libro',
        multiple: false,
        directory: false,
        filters: [{ name: 'Imágenes', extensions: IMAGE_EXTENSIONS }],
      });
      if (typeof selected !== 'string') return;
      const asset = await api.importImagePath(selected);
      insertImageNode(asset.path, asset.name);
      toast.push('success', 'Imagen añadida al libro');
    } catch (error) {
      toast.push('error', `No se pudo insertar la imagen: ${errorMessage(error)}`);
    }
  };

  const importAndInsertImage = async (file: File, at?: number) => {
    try {
      const dataUrl = await fileToDataUrl(file);
      const asset = await api.importImageBase64(file.name, dataUrl);
      insertImageNode(asset.path, file.name, at);
    } catch (error) {
      toast.push('error', `No se pudo importar la imagen: ${errorMessage(error)}`);
    }
  };

  const onImageDragOver = (event: ReactDragEvent<HTMLElement>) => {
    if (event.dataTransfer.types.includes('Files')) event.preventDefault();
  };

  const onImageDrop = (event: ReactDragEvent<HTMLElement>) => {
    const files = Array.from(event.dataTransfer.files).filter(isImageFile);
    if (files.length === 0 || !editor) return;
    event.preventDefault();
    const at = editor.view.posAtCoords({ left: event.clientX, top: event.clientY })?.pos;
    for (const file of files) void importAndInsertImage(file, at);
  };

  const onImagePaste = (event: ReactClipboardEvent<HTMLElement>) => {
    const files = Array.from(event.clipboardData.files).filter(isImageFile);
    if (files.length === 0) return;
    event.preventDefault();
    for (const file of files) void importAndInsertImage(file);
  };

  const applyImageAttrs = (changes: Partial<ImageAttrs>) => {
    if (!editor || !imageEdit) return;
    const pos = imageEdit.pos;
    const node = editor.state.doc.nodeAt(pos);
    if (!node || node.type.name !== 'image') return;
    editor.view.dispatch(
      editor.state.tr.setNodeMarkup(pos, undefined, { ...node.attrs, ...changes }),
    );
    setImageEdit((current) => (current ? { ...current, ...changes } : current));
  };

  const deleteImage = () => {
    if (!editor || !imageEdit) return;
    const pos = imageEdit.pos;
    editor.chain().focus().deleteRange({ from: pos, to: pos + 1 }).run();
    setImageEdit(null);
  };

  const closeImagePanel = () => {
    setImageEdit(null);
    editor?.commands.focus();
  };

  // ------------------------------------------------------------------
  // Buscar y reemplazar (texto literal o expresión regular)
  // ------------------------------------------------------------------

  const openFind = useCallback(() => {
    setFindOpen(true);
    requestAnimationFrame(() => {
      findInputRef.current?.focus();
      findInputRef.current?.select();
    });
  }, []);

  const collectMatches = useCallback((): FindMatch[] | null => {
    if (!editor || findText.length === 0) {
      setFindMessage('');
      return null;
    }
    const text = editor.state.doc;
    let regex: RegExp | null = null;
    if (useRegex) {
      try {
        regex = new RegExp(findText, caseSensitive ? 'g' : 'gi');
      } catch {
        setFindMessage('Expresión regular no válida');
        return null;
      }
    }
    const matches: FindMatch[] = [];
    text.descendants((proseNode, pos) => {
      if (!proseNode.isText || !proseNode.text) return;
      const contentText = proseNode.text;
      if (regex) {
        regex.lastIndex = 0;
        let found: RegExpExecArray | null;
        let guard = 0;
        while ((found = regex.exec(contentText)) !== null && guard < 5000) {
          guard += 1;
          const raw = found[0];
          if (raw.length === 0) {
            if (regex.lastIndex >= contentText.length) break;
            regex.lastIndex += 1;
            continue;
          }
          const single = new RegExp(regex.source, regex.flags.replace('g', ''));
          const replaced = raw.replace(single, replaceText);
          matches.push({ from: pos + found.index, to: pos + found.index + raw.length, replaced });
        }
      } else {
        const haystack = caseSensitive ? contentText : contentText.toLowerCase();
        const needle = caseSensitive ? findText : findText.toLowerCase();
        if (needle.length === 0) return;
        let index = haystack.indexOf(needle);
        while (index >= 0) {
          matches.push({
            from: pos + index,
            to: pos + index + needle.length,
            replaced: replaceText,
          });
          index = haystack.indexOf(needle, index + needle.length);
        }
      }
    });
    return matches;
  }, [editor, findText, replaceText, useRegex, caseSensitive]);

  const goToMatch = useCallback(
    (direction: 1 | -1, matchesArg?: FindMatch[] | null) => {
      if (!editor) return;
      const matches = matchesArg === undefined ? collectMatches() : matchesArg;
      if (!matches) return;
      if (matches.length === 0) {
        activeMatchRef.current = null;
        setFindMessage('Sin coincidencias');
        return;
      }
      const current = activeMatchRef.current;
      let index = current === null ? -1 : matches.findIndex((match) => match.from === current);
      if (index < 0) index = direction > 0 ? -1 : 0;
      const nextIndex = (index + direction + matches.length) % matches.length;
      const target = matches[nextIndex];
      activeMatchRef.current = target.from;
      setFindMessage(`${nextIndex + 1} de ${matches.length}`);
      editor.chain().setTextSelection({ from: target.from, to: target.to }).scrollIntoView().run();
    },
    [editor, collectMatches],
  );

  const replaceCurrent = useCallback(() => {
    if (!editor) return;
    const matches = collectMatches();
    if (!matches) return;
    if (matches.length === 0) {
      setFindMessage('Sin coincidencias');
      return;
    }
    const { from, to } = editor.state.selection;
    const target = matches.find((match) => match.from === from && match.to === to);
    if (!target) {
      activeMatchRef.current = null;
      goToMatch(1, matches);
      return;
    }
    const transaction = editor.state.tr.insertText(target.replaced, target.from, target.to);
    editor.view.dispatch(transaction);
    activeMatchRef.current = null;
    const updated = collectMatches();
    if (updated) {
      if (updated.length === 0) {
        setFindMessage('Sin coincidencias');
      } else {
        goToMatch(1, updated);
      }
    }
  }, [editor, collectMatches, goToMatch]);

  const replaceAll = useCallback(() => {
    if (!editor) return;
    const matches = collectMatches();
    if (!matches) return;
    if (matches.length === 0) {
      setFindMessage('Sin coincidencias');
      return;
    }
    const transaction = editor.state.tr;
    for (let i = matches.length - 1; i >= 0; i--) {
      const match = matches[i];
      transaction.insertText(match.replaced, match.from, match.to);
    }
    editor.view.dispatch(transaction);
    setFindMessage(
      `${matches.length} ${matches.length === 1 ? 'reemplazo' : 'reemplazos'}`,
    );
    activeMatchRef.current = null;
  }, [editor, collectMatches]);

  // Al cambiar el término de búsqueda reiniciamos el contador.
  useEffect(() => {
    activeMatchRef.current = null;
    setFindMessage('');
  }, [findText, useRegex, caseSensitive]);

  const closeFind = () => {
    setFindOpen(false);
    setFindMessage('');
    activeMatchRef.current = null;
    editor?.commands.focus();
  };

  // ------------------------------------------------------------------
  // Atajos de teclado del panel (Ctrl/⌘ + K, Ctrl/⌘ + F)
  // ------------------------------------------------------------------

  const onPaneKeyDown = (event: ReactKeyboardEvent<HTMLElement>) => {
    const mod = event.ctrlKey || event.metaKey;
    if (!mod) return;
    const key = event.key.toLowerCase();
    if (key === 'k' && editor?.isFocused) {
      event.preventDefault();
      event.stopPropagation();
      openLinkPopover();
    } else if (key === 'f') {
      event.preventDefault();
      event.stopPropagation();
      openFind();
    }
  };

  if (!editor) {
    return (
      <div className="editor-scroll">
        <div className="editor-sheet">
          <div className="editor-loading">Preparando el editor…</div>
        </div>
      </div>
    );
  }

  const inTable = editor.isActive('table');
  const blockValue = editor.isActive('heading', { level: 1 })
    ? 'h1'
    : editor.isActive('heading', { level: 2 })
      ? 'h2'
      : editor.isActive('heading', { level: 3 })
        ? 'h3'
        : 'p';

  return (
    <div
      className="editor-document"
      onKeyDown={onPaneKeyDown}
      onDragOver={onImageDragOver}
      onDrop={onImageDrop}
      onPaste={onImagePaste}
    >
      {!zen && (
        <div className="editor-toolbar" role="toolbar" aria-label="Formato de texto">
          <div className="tool-group">
            <ToolButton
              title="Deshacer (Ctrl+Z)"
              disabled={!editor.can().undo()}
              onClick={() => editor.chain().focus().undo().run()}
            >
              <Undo2 size={15} />
            </ToolButton>
            <ToolButton
              title="Rehacer (Ctrl+Mayús+Z)"
              disabled={!editor.can().redo()}
              onClick={() => editor.chain().focus().redo().run()}
            >
              <Redo2 size={15} />
            </ToolButton>
          </div>

          <div className="tool-group">
            <select
              className="tool-select"
              aria-label="Estilo de bloque"
              value={blockValue}
              onChange={(event) => {
                const value = event.target.value;
                if (value === 'h1') editor.chain().focus().toggleHeading({ level: 1 }).run();
                else if (value === 'h2') editor.chain().focus().toggleHeading({ level: 2 }).run();
                else if (value === 'h3') editor.chain().focus().toggleHeading({ level: 3 }).run();
                else editor.chain().focus().setParagraph().run();
              }}
            >
              <option value="p">Párrafo</option>
              <option value="h1">Título 1</option>
              <option value="h2">Título 2</option>
              <option value="h3">Título 3</option>
            </select>
          </div>

          <div className="tool-group">
            <ToolButton
              title="Negrita (Ctrl+B)"
              active={editor.isActive('bold')}
              onClick={() => editor.chain().focus().toggleBold().run()}
            >
              <Bold size={15} />
            </ToolButton>
            <ToolButton
              title="Cursiva (Ctrl+I)"
              active={editor.isActive('italic')}
              onClick={() => editor.chain().focus().toggleItalic().run()}
            >
              <Italic size={15} />
            </ToolButton>
            <ToolButton
              title="Tachado"
              active={editor.isActive('strike')}
              onClick={() => editor.chain().focus().toggleStrike().run()}
            >
              <Strikethrough size={15} />
            </ToolButton>
            <ToolButton
              title="Código en línea"
              active={editor.isActive('code')}
              onClick={() => editor.chain().focus().toggleCode().run()}
            >
              <Code size={15} />
            </ToolButton>
            <ToolButton
              title={editor.isActive('link') ? 'Editar enlace (Ctrl+K)' : 'Enlace (Ctrl+K)'}
              active={editor.isActive('link')}
              onClick={openLinkPopover}
            >
              <Link2 size={15} />
            </ToolButton>
          </div>

          <div className="tool-group">
            <ToolButton
              title="Cita en bloque"
              active={editor.isActive('blockquote')}
              onClick={() => editor.chain().focus().toggleBlockquote().run()}
            >
              <Quote size={15} />
            </ToolButton>
            <ToolButton
              title="Lista con viñetas"
              active={editor.isActive('bulletList')}
              onClick={() => editor.chain().focus().toggleBulletList().run()}
            >
              <List size={15} />
            </ToolButton>
            <ToolButton
              title="Lista numerada"
              active={editor.isActive('orderedList')}
              onClick={() => editor.chain().focus().toggleOrderedList().run()}
            >
              <ListOrdered size={15} />
            </ToolButton>
            <ToolButton
              title="Separador de escena"
              onClick={() => editor.chain().focus().setHorizontalRule().run()}
            >
              <Minus size={15} />
            </ToolButton>
            <ToolButton
              title="Insertar tabla 3 × 3"
              onClick={() =>
                editor
                  .chain()
                  .focus()
                  .insertTable({ rows: 3, cols: 3, withHeaderRow: true })
                  .run()
              }
            >
              <Table2 size={15} />
            </ToolButton>
            {inTable && (
              <>
                <ToolButton
                  title="Añadir fila debajo"
                  onClick={() => editor.chain().focus().addRowAfter().run()}
                >
                  <Rows3 size={15} />
                </ToolButton>
                <ToolButton
                  title="Añadir columna a la derecha"
                  onClick={() => editor.chain().focus().addColumnAfter().run()}
                >
                  <Columns3 size={15} />
                </ToolButton>
                <ToolButton
                  title="Eliminar tabla"
                  onClick={() => editor.chain().focus().deleteTable().run()}
                >
                  <Trash2 size={15} />
                </ToolButton>
              </>
            )}
          </div>

          <div className="tool-group">
            <ToolButton
              title="Nota al pie (se numera al componer)"
              onClick={() => insertNote('footnote')}
            >
              <Superscript size={15} />
            </ToolButton>
            <ToolButton
              title="Nota final (se numera al componer)"
              onClick={() => insertNote('endnote')}
            >
              <ListEnd size={15} />
            </ToolButton>
            <ToolButton title="Insertar imagen (también puedes arrastrar o pegar)" onClick={() => void insertImageFromPicker()}>
              <ImagePlus size={15} />
            </ToolButton>
            <ToolButton
              title="Citar una fuente de la biblioteca"
              active={citationOpen}
              onClick={openCitationPicker}
            >
              <BookOpen size={15} />
            </ToolButton>
          </div>

          <div className="tool-group tool-group-end">
            <ToolButton
              title="Buscar y reemplazar (Ctrl+F)"
              active={findOpen}
              onClick={() => (findOpen ? closeFind() : openFind())}
            >
              <Search size={15} />
            </ToolButton>
          </div>
        </div>
      )}

      {linkOpen && (
        <div className="link-popover" role="dialog" aria-label="Editar enlace">
          <Link2 size={14} className="link-popover-icon" />
          <input
            ref={linkInputRef}
            type="text"
            value={linkUrl}
            placeholder="https://ejemplo.com"
            spellCheck={false}
            onChange={(event) => setLinkUrl(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === 'Enter') {
                event.preventDefault();
                applyLink();
              } else if (event.key === 'Escape') {
                event.preventDefault();
                setLinkOpen(false);
                editor.commands.focus();
              }
            }}
          />
          <button type="button" className="btn btn-primary btn-sm" onClick={applyLink}>
            Aplicar
          </button>
          <button
            type="button"
            className="btn btn-ghost btn-sm"
            onClick={removeLink}
            title="Quitar enlace"
          >
            <Unlink size={14} /> Quitar
          </button>
          <button
            type="button"
            className="icon-btn"
            aria-label="Cerrar"
            onClick={() => {
              setLinkOpen(false);
              editor.commands.focus();
            }}
          >
            <X size={14} />
          </button>
        </div>
      )}

      {noteEdit && (
        <div
          className="note-panel"
          role="dialog"
          aria-label={
            noteEdit.kind === 'footnote' ? 'Editar nota al pie' : 'Editar nota final'
          }
        >
          <div className="note-panel-head">
            {noteEdit.kind === 'footnote' ? (
              <Superscript size={14} className="note-panel-icon" aria-hidden />
            ) : (
              <ListEnd size={14} className="note-panel-icon" aria-hidden />
            )}
            <span className="note-panel-title">
              {noteEdit.kind === 'footnote' ? 'Nota al pie' : 'Nota final'} ·{' '}
              {noteEdit.index}
            </span>
            <span className="note-panel-hint">Se numera sola al componer el PDF</span>
            <span className="note-panel-actions">
              <button
                type="button"
                className="icon-btn"
                title="Eliminar nota"
                aria-label="Eliminar nota"
                onClick={() => deleteNote(noteEdit.id)}
              >
                <Trash2 size={14} />
              </button>
              <button
                type="button"
                className="icon-btn"
                title="Cerrar (Esc)"
                aria-label="Cerrar panel de nota"
                onClick={closeNotePanel}
              >
                <X size={14} />
              </button>
            </span>
          </div>
          <textarea
            ref={noteInputRef}
            value={noteEdit.body}
            placeholder={
              noteEdit.kind === 'footnote'
                ? 'Texto de la nota al pie…'
                : 'Texto de la nota final…'
            }
            rows={2}
            onChange={(event) => {
              const body = event.target.value;
              setNoteEdit((current) => (current ? { ...current, body } : current));
              applyNoteBody(noteEdit.id, body);
            }}
            onKeyDown={(event) => {
              if (event.key === 'Escape') {
                event.preventDefault();
                closeNotePanel();
              }
            }}
          />
        </div>
      )}

      {imageEdit && (
        <div className="note-panel" role="dialog" aria-label="Ajustar imagen">
          <div className="note-panel-head">
            <ImagePlus size={14} className="note-panel-icon" aria-hidden />
            <span className="note-panel-title">Imagen</span>
            <span className="note-panel-hint">{imageEdit.src}</span>
            <span className="note-panel-actions">
              <button
                type="button"
                className="icon-btn"
                title="Eliminar imagen"
                aria-label="Eliminar imagen"
                onClick={deleteImage}
              >
                <Trash2 size={14} />
              </button>
              <button
                type="button"
                className="icon-btn"
                title="Cerrar (Esc)"
                aria-label="Cerrar panel de imagen"
                onClick={closeImagePanel}
              >
                <X size={14} />
              </button>
            </span>
          </div>
          <input
            className="note-panel-input"
            type="text"
            value={imageEdit.caption}
            placeholder="Pie de figura (se numera solo al componer)…"
            maxLength={400}
            onChange={(event) => applyImageAttrs({ caption: event.target.value })}
            onKeyDown={(event) => {
              if (event.key === 'Escape') {
                event.preventDefault();
                closeImagePanel();
              }
            }}
          />
          <div className="image-panel-row">
            <span className="image-panel-label">Alineación</span>
            {(
              [
                ['left', 'Izquierda'],
                ['center', 'Centro'],
                ['right', 'Derecha'],
              ] as [ImageAlign, string][]
            ).map(([value, label]) => (
              <button
                key={value}
                type="button"
                className={`find-toggle ${imageEdit.align === value ? 'is-active' : ''}`}
                aria-pressed={imageEdit.align === value}
                onClick={() => applyImageAttrs({ align: value })}
              >
                {label}
              </button>
            ))}
            <span className="image-panel-label">Ancho</span>
            <input
              className="image-panel-range"
              type="range"
              min={10}
              max={100}
              step={5}
              value={imageEdit.width}
              onChange={(event) => applyImageAttrs({ width: Number(event.target.value) })}
            />
            <span className="image-panel-value">{imageEdit.width}%</span>
          </div>
        </div>
      )}

      {citationOpen && (
        <div className="citation-picker" role="dialog" aria-label="Seleccionar fuente para citar">
          <div className="citation-picker-search">
            <Search size={13} aria-hidden />
            <input
              ref={citationInputRef}
              type="text"
              value={citationQuery}
              placeholder="Buscar por título, autor o clave…"
              aria-label="Buscar fuente"
              onChange={(event) => setCitationQuery(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === 'Escape') {
                  event.preventDefault();
                  setCitationOpen(false);
                }
              }}
            />
            <button
              type="button"
              className="icon-btn"
              aria-label="Cerrar selector de cita"
              onClick={() => setCitationOpen(false)}
            >
              <X size={14} />
            </button>
          </div>
          <div className="citation-picker-list">
            {references.length === 0 ? (
              <p className="citation-picker-empty">
                La biblioteca está vacía. Importa o crea fuentes en el panel Bibliografía.
              </p>
            ) : citationMatches.length === 0 ? (
              <p className="citation-picker-empty">Ninguna fuente coincide con «{citationQuery.trim()}».</p>
            ) : (
              citationMatches.map((reference) => (
                <button
                  key={reference.id}
                  type="button"
                  className="citation-picker-item"
                  onClick={() => insertCitation(reference.cite_key)}
                >
                  <span className="citation-picker-title">{referenceTitle(reference)}</span>
                  <span className="citation-picker-meta">
                    {reference.cite_key ? `@${reference.cite_key}` : 'sin clave'}
                    {reference.year ? ` · ${reference.year}` : ''}
                  </span>
                </button>
              ))
            )}
          </div>
        </div>
      )}

      {findOpen && (
        <div className="find-bar" role="search" aria-label="Buscar y reemplazar">
          <div className="find-row">
            <div className="find-input-wrap">
              <Search size={14} aria-hidden />
              <input
                ref={findInputRef}
                type="text"
                value={findText}
                placeholder="Buscar en el documento…"
                spellCheck={false}
                onChange={(event) => setFindText(event.target.value)}
                onKeyDown={(event) => {
                  if (event.key === 'Enter') {
                    event.preventDefault();
                    goToMatch(event.shiftKey ? -1 : 1);
                  } else if (event.key === 'Escape') {
                    event.preventDefault();
                    closeFind();
                  }
                }}
              />
            </div>
            <button
              type="button"
              className={`find-toggle ${caseSensitive ? 'is-active' : ''}`}
              title="Coincidir mayúsculas y minúsculas"
              aria-pressed={caseSensitive}
              onClick={() => setCaseSensitive((value) => !value)}
            >
              Aa
            </button>
            <button
              type="button"
              className={`find-toggle mono ${useRegex ? 'is-active' : ''}`}
              title="Usar expresión regular"
              aria-pressed={useRegex}
              onClick={() => setUseRegex((value) => !value)}
            >
              .*
            </button>
            <span className="find-message" aria-live="polite">
              {findMessage}
            </span>
            <button
              type="button"
              className="icon-btn"
              title="Coincidencia anterior (Mayús+Intro)"
              aria-label="Coincidencia anterior"
              onClick={() => goToMatch(-1)}
            >
              <ArrowUp size={15} />
            </button>
            <button
              type="button"
              className="icon-btn"
              title="Coincidencia siguiente (Intro)"
              aria-label="Coincidencia siguiente"
              onClick={() => goToMatch(1)}
            >
              <ArrowDown size={15} />
            </button>
            <button
              type="button"
              className="icon-btn"
              title="Cerrar (Esc)"
              aria-label="Cerrar búsqueda"
              onClick={closeFind}
            >
              <X size={15} />
            </button>
          </div>
          <div className="find-row">
            <div className="find-input-wrap">
              <span className="find-replace-icon" aria-hidden>
                ⇄
              </span>
              <input
                type="text"
                value={replaceText}
                placeholder={
                  useRegex ? 'Reemplazar ($1, $2… para grupos)' : 'Reemplazar por…'
                }
                spellCheck={false}
                onChange={(event) => setReplaceText(event.target.value)}
                onKeyDown={(event) => {
                  if (event.key === 'Enter') {
                    event.preventDefault();
                    replaceCurrent();
                  } else if (event.key === 'Escape') {
                    event.preventDefault();
                    closeFind();
                  }
                }}
              />
            </div>
            <button
              type="button"
              className="btn btn-secondary btn-sm"
              disabled={!findText}
              onClick={replaceCurrent}
            >
              Reemplazar
            </button>
            <button
              type="button"
              className="btn btn-secondary btn-sm"
              disabled={!findText}
              onClick={replaceAll}
            >
              Todos
            </button>
          </div>
        </div>
      )}

      <div className="editor-scroll" ref={scrollRef}>
        <div
          className="editor-sheet"
          style={{ '--dim-opacity': dimOpacity } as CSSProperties}
        >
          <EditorContent
            editor={editor}
            className={`editor-content ${highlightActive ? 'is-highlighting' : ''}`}
          />
        </div>
      </div>

      {!zen && (
        <footer className="editor-footer">
          <div className="editor-foot-stats">
            <span>
              <strong>{formatNumber(stats.words)}</strong>{' '}
              {stats.words === 1 ? 'palabra' : 'palabras'}
            </span>
            <span className="foot-sep">·</span>
            <span>{formatNumber(stats.paragraphs)} párr.</span>
            <span className="foot-sep">·</span>
            <span>{formatNumber(bookWords)} en el libro</span>
          </div>
          <div className="editor-foot-toggles">
            <button
              type="button"
              className={`foot-toggle ${typewriter ? 'is-active' : ''}`}
              title="Mantener el cursor en el centro mientras escribes"
              aria-pressed={typewriter}
              onClick={onToggleTypewriter}
            >
              Typewriter
            </button>
            <button
              type="button"
              className={`foot-toggle ${highlightActive ? 'is-active' : ''}`}
              title="Atenuar todo salvo el párrafo en el que estás"
              aria-pressed={highlightActive}
              onClick={onToggleHighlight}
            >
              Párrafo activo
            </button>
          </div>
        </footer>
      )}
    </div>
  );
}

// Evita que el efecto de eventos dependa de dos callbacks cambiantes.
function scheduleSafely(a: () => void, b: () => void): () => void {
  return useMemoizedIdentity(() => () => {
    a();
    b();
  });
}

// Identidad estable para el planificador de rAF: los callbacks se leen a
// través de la referencia que devuelve esta función auxiliar.
function useMemoizedIdentity<T>(factory: () => T): T {
  const ref = useRef<T | null>(null);
  if (ref.current === null) ref.current = factory();
  return ref.current;
}

/** Referencia tipada para `Editor` usada en las firmas de ayuda. */
export type { Editor };
