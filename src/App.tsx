import { useCallback, useEffect, useMemo, useRef, useState, type FormEvent } from 'react';
import { open, save } from '@tauri-apps/plugin-dialog';
import {
  BookOpen,
  Check,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  Download,
  FilePlus2,
  FolderOpen,
  House,
  Plus,
  RefreshCw,
  Settings,
  Settings2,
  Sparkles,
} from 'lucide-react';
import { api, errorMessage, isTauriRuntime } from './api';
import { BrandMark } from './components/BrandMark';
import { EditorPane } from './components/EditorPane';
import { DesignModal } from './components/DesignModal';
import { Modal } from './components/Modal';
import { NewProjectModal } from './components/NewProjectModal';
import { ReferencesPanel } from './components/ReferencesPanel';
import { ResearchPanel } from './components/ResearchPanel';
import { SettingsModal } from './components/SettingsModal';
import { Sidebar } from './components/Sidebar';
import { LogoIntro, claimIntro } from './components/LogoIntro';
import { Tour } from './components/Tour';
import { Welcome } from './components/Welcome';
import { useToast } from './components/Toasts';
import { useSettings } from './lib/SettingsContext';
import { addStats, computeStats, formatNumber } from './lib/stats';
import { defaultSelection, findNode, mapNode } from './lib/tree';
import { addRecent, fileStem, loadRecents, removeRecent } from './lib/storage';
import { allowedChildren, KIND_DEFAULT_TITLE, KIND_LABEL } from './types';
import type {
  DocStats,
  ExportOutcome,
  NodeKind,
  OutlineNode,
  PreviewResult,
  ProjectPayload,
  ProseDoc,
  RecentProject,
  Reference,
  ResearchCard,
  TemplateInfo,
} from './types';

const EMPTY_STATS: DocStats = {
  words: 0,
  characters: 0,
  characters_no_spaces: 0,
  paragraphs: 0,
  reading_minutes: 0,
};

type ExportFormat = 'pdf' | 'markdown' | 'html' | 'epub' | 'docx';

const TOUR_STORAGE_KEY = 'signatura.tutorial.v1';

/** Indica si el tutorial ya se completó en este equipo. */
function tourAlreadySeen(): boolean {
  try {
    return localStorage.getItem(TOUR_STORAGE_KEY) === 'done';
  } catch {
    return false;
  }
}

/** El sistema pide reducir el movimiento. */
function prefersReducedMotion(): boolean {
  return window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;
}

export function App() {
  const toast = useToast();
  const { settings } = useSettings();
  const [templates, setTemplates] = useState<TemplateInfo[]>([]);
  const [defaultDir, setDefaultDir] = useState('');
  const [recents, setRecents] = useState<RecentProject[]>(loadRecents);
  const [project, setProject] = useState<ProjectPayload | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [documents, setDocuments] = useState<Record<string, ProseDoc>>({});
  const [showNew, setShowNew] = useState(false);
  const [showDesign, setShowDesign] = useState(false);
  const [showAdd, setShowAdd] = useState(false);
  const [addParentId, setAddParentId] = useState<string | null>(null);
  const [addKind, setAddKind] = useState<NodeKind>('chapter');
  const [addTitle, setAddTitle] = useState('');
  const [renameTarget, setRenameTarget] = useState<OutlineNode | null>(null);
  const [renameTitle, setRenameTitle] = useState('');
  const [leftOpen, setLeftOpen] = useState(settings.panelsOpenByDefault);
  const [rightOpen, setRightOpen] = useState(settings.panelsOpenByDefault);
  const [focusMode, setFocusMode] = useState(false);
  const [showSettings, setShowSettings] = useState(false);
  const [typewriter, setTypewriter] = useState(false);
  const [highlightActive, setHighlightActive] = useState(false);
  const [saveState, setSaveState] = useState<'saved' | 'saving' | 'error'>('saved');
  const [exporting, setExporting] = useState(false);
  const [exportMenuOpen, setExportMenuOpen] = useState(false);
  const [preview, setPreview] = useState<PreviewResult | null>(null);
  const [previewLoading, setPreviewLoading] = useState(false);
  const [researchFocusId, setResearchFocusId] = useState<string | null>(null);
  const [inspectorTab, setInspectorTab] = useState<'libro' | 'investigacion' | 'bibliografia'>('libro');
  const titleTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const pendingDocs = useRef(new Set<string>());
  const saveTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const docRevision = useRef(new Map<string, number>());

  // Intro del logotipo: se muestra al arrancar y como transición entre el
  // inicio y el editor (en ambos sentidos).
  const [intro, setIntro] = useState<{ id: number; variant: 'startup' | 'transition' } | null>(null);
  const introId = useRef(0);
  const introResolve = useRef<(() => void) | null>(null);
  const startupChecked = useRef(false);
  const canAnimate = settings.animations && !prefersReducedMotion();

  const beginIntro = useCallback((variant: 'startup' | 'transition') => {
    introId.current += 1;
    // Si quedaba una intro pendiente, se da por terminada.
    introResolve.current?.();
    const promise = new Promise<void>((resolve) => {
      introResolve.current = resolve;
    });
    setIntro({ id: introId.current, variant });
    return promise;
  }, []);

  const finishIntro = useCallback(() => {
    setIntro(null);
    const resolve = introResolve.current;
    introResolve.current = null;
    resolve?.();
  }, []);

  // Intro de arranque: una vez por sesión y sólo con animaciones activas.
  useEffect(() => {
    if (startupChecked.current) return;
    startupChecked.current = true;
    if (!settings.animations || prefersReducedMotion()) return;
    if (claimIntro()) void beginIntro('startup');
    // Sólo se decide al montar la aplicación.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Tutorial: se muestra una sola vez, cuando ya hay un libro abierto y ningún
  // overlay tapa la pantalla.
  const tourSeen = useRef(tourAlreadySeen());
  const [tourActive, setTourActive] = useState(false);
  const startTour = useCallback(() => {
    setFocusMode(false);
    setLeftOpen(true);
    setRightOpen(true);
    setTourActive(true);
  }, []);

  const finishTour = useCallback(() => {
    tourSeen.current = true;
    setTourActive(false);
    try {
      localStorage.setItem(TOUR_STORAGE_KEY, 'done');
    } catch {
      /* sin almacenamiento local el tutorial se repetirá la próxima vez */
    }
  }, []);

  useEffect(() => {
    if (!project || intro || tourActive || tourSeen.current) return;
    startTour();
  }, [project, intro, tourActive, startTour]);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    api.listTemplates().then(setTemplates).catch((error) => toast.push('error', errorMessage(error)));
    api.defaultProjectsDir().then(setDefaultDir).catch(() => undefined);
  }, [toast]);

  // Reabrir el último libro al iniciar si así se prefieren.
  const openLastBookDone = useRef(false);
  useEffect(() => {
    if (openLastBookDone.current || !settings.openLastBook || !isTauriRuntime()) return;
    openLastBookDone.current = true;
    const last = loadRecents()[0];
    // Al reabrir al arrancar ya está la intro de inicio, sin transición extra.
    if (last) void openProjectPath(last.path, false);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [settings.openLastBook]);

  useEffect(() => {
    if (!focusMode) return;
    const leaveFocus = (event: KeyboardEvent) => {
      if (event.key === 'Escape') setFocusMode(false);
    };
    window.addEventListener('keydown', leaveFocus);
    return () => window.removeEventListener('keydown', leaveFocus);
  }, [focusMode]);

  const acceptProject = useCallback((payload: ProjectPayload) => {
    setProject(payload);
    setDocuments(payload.documents);
    setSelectedId(defaultSelection(payload.outline));
    setPreview(null);
    setSaveState('saved');
    const entry: RecentProject = {
      path: payload.root,
      title: payload.meta.book.title,
      author: payload.meta.book.author,
      folder_name: payload.folder_name,
      template_id: payload.meta.project.template_id,
      opened_at: new Date().toISOString(),
    };
    setRecents(addRecent(entry));
  }, []);

  const openProjectPath = useCallback(async (path: string, withTransition = true) => {
    // La intro opaca cubre la carga y el cambio de pantalla; se espera a que
    // termine la animación aunque el libro ya esté listo.
    const introPromise = withTransition && canAnimate ? beginIntro('transition') : null;
    try {
      const payload = await api.openProject(path);
      acceptProject(payload);
      if (introPromise) await introPromise;
    } catch (error) {
      if (introPromise) finishIntro();
      toast.push('error', errorMessage(error));
    }
  }, [acceptProject, toast, canAnimate, beginIntro, finishIntro]);

  const browseProject = async () => {
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: 'Abrir carpeta de libro',
        defaultPath: defaultDir || undefined,
      });
      if (typeof selected === 'string') await openProjectPath(selected);
    } catch (error) {
      toast.push('error', errorMessage(error));
    }
  };

  const openRecent = (entry: RecentProject) => void openProjectPath(entry.path);

  // Volver al inicio: opcionalmente crea un respaldo y limpia la sesión.
  const closeBook = async () => {
    if (!project) return;
    if (settings.autoBackupOnClose) {
      try {
        await api.createBackup(null);
      } catch {
        /* un fallo de respaldo no debe impedir cerrar el libro */
      }
    }
    if (saveTimer.current) clearTimeout(saveTimer.current);
    pendingDocs.current.clear();
    // Transición de vuelta al inicio con la misma animación de arranque.
    if (canAnimate) void beginIntro('transition');
    setProject(null);
    setDocuments({});
    setSelectedId(null);
    setPreview(null);
    setSaveState('saved');
    setFocusMode(false);
  };

  const statsById = useMemo(() => {
    const result: Record<string, DocStats> = {};
    for (const [id, doc] of Object.entries(documents)) result[id] = computeStats(doc);
    return result;
  }, [documents]);

  // Documentos de preliminares/apéndices que pueden excluirse del conteo.
  const excludedFromCount = useMemo(() => {
    const ids = new Set<string>();
    if (!project || settings.countFrontMatter) return ids;
    const walk = (nodes: OutlineNode[]) => {
      for (const node of nodes) {
        if (
          node.kind === 'copyright' ||
          node.kind === 'dedication' ||
          node.kind === 'epigraph' ||
          node.kind === 'preface' ||
          node.kind === 'appendix'
        ) {
          ids.add(node.id);
        }
        walk(node.children);
      }
    };
    walk(project.outline.nodes);
    return ids;
  }, [project, settings.countFrontMatter]);

  const totalStats = useMemo(() => {
    let total: DocStats = { ...EMPTY_STATS };
    for (const [id, stats] of Object.entries(statsById)) {
      if (excludedFromCount.has(id)) continue;
      total = addStats(total, stats);
    }
    total.reading_minutes =
      total.words > 0 ? Math.ceil(total.words / settings.readingSpeed) : 0;
    return total;
  }, [statsById, excludedFromCount, settings.readingSpeed]);

  const selectedNode = project && selectedId ? findNode(project.outline, selectedId) : null;
  const selectedDocument = selectedId ? documents[selectedId] : undefined;
  const selectedStats = selectedId ? statsById[selectedId] ?? EMPTY_STATS : EMPTY_STATS;

  // Escritura atómica en Rust con una pausa breve para no guardar cada tecla.
  useEffect(() => {
    if (!project || pendingDocs.current.size === 0) return;
    setSaveState('saving');
    if (saveTimer.current) clearTimeout(saveTimer.current);
    saveTimer.current = setTimeout(async () => {
      const revisions = new Map<string, number>();
      const writes: Promise<unknown>[] = [];
      for (const id of pendingDocs.current) {
        const document = documents[id];
        if (!document) continue;
        const revision = docRevision.current.get(id) ?? 0;
        revisions.set(id, revision);
        writes.push(api.saveDocument(id, document));
      }
      try {
        await Promise.all(writes);
        for (const [id, revision] of revisions) {
          if (docRevision.current.get(id) === revision) pendingDocs.current.delete(id);
        }
        setSaveState(pendingDocs.current.size ? 'saving' : 'saved');
      } catch (error) {
        setSaveState('error');
        toast.push('error', `No se pudo guardar el texto: ${errorMessage(error)}`);
      }
    }, settings.autosaveDelay);
    return () => {
      if (saveTimer.current) clearTimeout(saveTimer.current);
    };
  }, [documents, project, toast, settings.autosaveDelay]);

  const handleDocChange = (id: string, document: ProseDoc) => {
    docRevision.current.set(id, (docRevision.current.get(id) ?? 0) + 1);
    pendingDocs.current.add(id);
    setDocuments((current) => ({ ...current, [id]: document }));
  };

  const handleTitleChange = (id: string, title: string) => {
    if (!project) return;
    setProject((current) => current
      ? { ...current, outline: mapNode(current.outline, id, (node) => ({ ...node, title })) }
      : current);
    if (titleTimer.current) clearTimeout(titleTimer.current);
    titleTimer.current = setTimeout(async () => {
      try {
        const outline = await api.renameNode(id, title);
        setProject((current) => current ? { ...current, outline } : current);
      } catch (error) {
        toast.push('error', errorMessage(error));
      }
    }, 450);
  };

  const startAdd = (parentId: string | null) => {
    const parent = parentId && project ? findNode(project.outline, parentId) : null;
    const kinds = allowedChildren(parent?.kind ?? null);
    const initialKind = kinds.includes('chapter') ? 'chapter' : kinds[0] ?? 'chapter';
    setAddParentId(parentId);
    setAddKind(initialKind);
    setAddTitle(KIND_DEFAULT_TITLE[initialKind]);
    setShowAdd(true);
  };

  const addNode = async (event: FormEvent) => {
    event.preventDefault();
    try {
      const added = await api.addNode(addParentId, addKind, addTitle.trim());
      setProject((current) => current ? { ...current, outline: added.outline } : current);
      setSelectedId(added.id);
      setShowAdd(false);
      toast.push('success', `${KIND_LABEL[addKind]} añadido`);
    } catch (error) {
      toast.push('error', errorMessage(error));
    }
  };

  const startRename = (node: OutlineNode) => {
    setRenameTarget(node);
    setRenameTitle(node.title);
  };

  const saveRename = async (event: FormEvent) => {
    event.preventDefault();
    if (!renameTarget) return;
    try {
      const outline = await api.renameNode(renameTarget.id, renameTitle.trim());
      setProject((current) => current ? { ...current, outline } : current);
      setRenameTarget(null);
    } catch (error) {
      toast.push('error', errorMessage(error));
    }
  };

  const deleteNode = async (node: OutlineNode) => {
    if (!window.confirm(`¿Eliminar «${node.title || KIND_LABEL[node.kind]}» y su contenido?`)) return;
    try {
      const removedIds = await api.deleteNode(node.id);
      const branchIds = nodeIdsInBranch(node);
      for (const id of removedIds) {
        pendingDocs.current.delete(id);
        docRevision.current.delete(id);
      }
      const nextOutline = project
        ? { ...project.outline, nodes: removeBranch(project.outline.nodes, node.id) }
        : null;
      setProject((current) => current && nextOutline ? { ...current, outline: nextOutline } : current);
      setDocuments((current) => Object.fromEntries(Object.entries(current).filter(([id]) => !removedIds.includes(id))));
      setSelectedId((current) => current && branchIds.includes(current)
        ? (nextOutline ? defaultSelection(nextOutline) : null)
        : current);
      toast.push('success', 'Elemento eliminado');
    } catch (error) {
      toast.push('error', errorMessage(error));
    }
  };

  const moveNode = async (id: string, parentId: string | null, index: number) => {
    try {
      const outline = await api.moveNode(id, parentId, index);
      setProject((current) => current ? { ...current, outline } : current);
    } catch (error) {
      toast.push('error', errorMessage(error));
    }
  };

  // La búsqueda global puede saltar a una ficha de investigación.
  const openResearch = (id: string) => {
    setResearchFocusId(id);
    setInspectorTab('investigacion');
    setRightOpen(true);
    setFocusMode(false);
  };

  const handleResearchChanged = useCallback((cards: ResearchCard[]) => {
    setProject((current) => (current ? { ...current, research: cards } : current));
  }, []);

  const handleReferencesChanged = useCallback((references: Reference[]) => {
    setProject((current) => (current ? { ...current, references } : current));
  }, []);

  const exportBook = async (format: ExportFormat) => {
    if (!project || exporting) return;
    const options: Record<
      ExportFormat,
      { title: string; ext: string; filter: string; run: (path: string) => Promise<string> }
    > = {
      pdf: {
        title: 'Exportar libro a PDF',
        ext: 'pdf',
        filter: 'Documento PDF',
        run: async (path) => {
          const outcome: ExportOutcome = await api.exportPdf(path);
          return `${outcome.pages} páginas`;
        },
      },
      markdown: {
        title: 'Exportar libro a Markdown',
        ext: 'md',
        filter: 'Markdown',
        run: (path) => api.exportMarkdown(path),
      },
      html: {
        title: 'Exportar libro a HTML',
        ext: 'html',
        filter: 'HTML',
        run: (path) => api.exportHtml(path),
      },
      epub: {
        title: 'Exportar libro a EPUB',
        ext: 'epub',
        filter: 'EPUB',
        run: (path) => api.exportEpub(path),
      },
      docx: {
        title: 'Exportar libro a DOCX',
        ext: 'docx',
        filter: 'Documento Word',
        run: (path) => api.exportDocx(path),
      },
    };
    const entry = options[format];
    try {
      const path = await save({
        title: entry.title,
        defaultPath: `${project.root}/${project.folder_name}.${entry.ext}`,
        filters: [{ name: entry.filter, extensions: [entry.ext] }],
      });
      if (!path) return;
      setExporting(true);
      const detail = await entry.run(path);
      toast.push('success', `${entry.filter} exportado · ${detail}`);
    } catch (error) {
      toast.push('error', `No se pudo exportar: ${errorMessage(error)}`);
    } finally {
      setExporting(false);
    }
  };

  const refreshPreview = async () => {
    setPreviewLoading(true);
    try {
      setPreview(await api.compilePreview(1.05));
    } catch (error) {
      toast.push('error', `No se pudo componer la vista previa: ${errorMessage(error)}`);
    } finally {
      setPreviewLoading(false);
    }
  };

  // Overlay de la intro del logotipo; va primero en ambos árboles para que no
  // se remonte al pasar de la pantalla de inicio al libro.
  const introOverlay = intro ? (
    <LogoIntro key={intro.id} variant={intro.variant} onDone={finishIntro} />
  ) : null;

  if (!project) {
    return (
      <>
        {introOverlay}
        <Welcome
          recents={recents}
          templates={templates}
          onNew={() => setShowNew(true)}
          onBrowse={() => void browseProject()}
          onOpenRecent={openRecent}
          onRemoveRecent={(path) => setRecents(removeRecent(path))}
          onOpenSettings={() => setShowSettings(true)}
        />
        {showNew && (
          <NewProjectModal
            templates={templates}
            initialParentDir={defaultDir}
            onClose={() => setShowNew(false)}
            onCreated={(payload) => {
              // Crear un libro también entra con la transición del logotipo.
              const introPromise = canAnimate ? beginIntro('transition') : null;
              acceptProject(payload);
              setShowNew(false);
              if (introPromise) void introPromise;
            }}
          />
        )}
        {showSettings && (
          <SettingsModal
            onClose={() => setShowSettings(false)}
            onReplayTour={() => {
              toast.push('info', 'Abre un libro para ver el tutorial del editor.');
            }}
          />
        )}
      </>
    );
  }

  // El modo enfoque decide qué oculta según los ajustes.
  const hidePanels = focusMode && (settings.focusHide === 'panels' || settings.focusHide === 'both');
  const hideTopbar = focusMode && (settings.focusHide === 'topbar' || settings.focusHide === 'both');
  const hideCounter = focusMode && settings.focusHide === 'counter';
  const leftCollapsed = !leftOpen || hidePanels;
  const rightCollapsed = !rightOpen || hidePanels;
  return (
    <>
      {introOverlay}
      <main className={`workspace ${focusMode ? 'is-focus' : ''}`}>
      {!hideTopbar && (
        <header className="workbar">
          <div className="workbar-brand">
            <BrandMark size={21} />
            <span>Signatura</span>
            <span className="workbar-divider" />
            <button
              type="button"
              className="icon-btn"
              title="Volver al inicio"
              aria-label="Volver al inicio para crear u abrir otro libro"
              data-tour="home"
              onClick={() => void closeBook()}
            >
              <House size={16} />
            </button>
            <button type="button" className="book-location" title={project.root} onClick={() => toast.push('info', project.root)}>
              <BookOpen size={14} /> {project.meta.book.title}
              <ChevronDown size={13} />
            </button>
          </div>
          <div className="workbar-actions">
            {!hideCounter && (
              <span className="save-indicator" data-state={saveState}>
                <span className="save-dot" />
                {saveState === 'saving' ? 'Guardando' : saveState === 'error' ? 'Error al guardar' : 'Guardado'}
              </span>
            )}
            {focusMode && <span className="focus-label"><Sparkles size={14} /> Enfoque</span>}
            <button type="button" className="btn btn-ghost design-trigger" data-tour="design" onClick={() => setShowDesign(true)} title="Configurar datos y composición del libro">
              <Settings2 size={15} /> Diseño
            </button>
            <div className="export-menu-wrap" data-tour="export">
              <button
                type="button"
                className="btn btn-export"
                aria-haspopup="menu"
                aria-expanded={exportMenuOpen}
                onClick={() => setExportMenuOpen((value) => !value)}
                disabled={exporting}
              >
                <Download size={15} /> {exporting ? 'Componiendo…' : 'Exportar'}
                <ChevronDown size={13} />
              </button>
              {exportMenuOpen && (
                <>
                  <div className="export-menu-backdrop" onClick={() => setExportMenuOpen(false)} />
                  <div className="export-menu" role="menu" aria-label="Formatos de exportación">
                    {([
                      ['pdf', 'PDF editorial', 'Compuesto con Typst'],
                      ['epub', 'EPUB 3', 'Libro electrónico'],
                      ['docx', 'DOCX', 'Documento Word editable'],
                      ['markdown', 'Markdown', 'Texto plano enriquecido'],
                      ['html', 'HTML', 'Documento autocontenido'],
                    ] as [ExportFormat, string, string][]).map(([format, label, hint]) => (
                      <button
                        key={format}
                        type="button"
                        role="menuitem"
                        onClick={() => {
                          setExportMenuOpen(false);
                          void exportBook(format);
                        }}
                      >
                        <span>{label}</span>
                        <small>{hint}</small>
                      </button>
                    ))}
                  </div>
                </>
              )}
            </div>
            <button type="button" className="icon-btn" title="Ajustes" aria-label="Abrir ajustes" data-tour="settings" onClick={() => setShowSettings(true)}>
              <Settings size={16} />
            </button>
          </div>
        </header>
      )}

      <div className={`workbench ${leftCollapsed ? 'left-closed' : ''} ${rightCollapsed ? 'right-closed' : ''}`}>
        <Sidebar
          outline={project.outline}
          documents={documents}
          research={project.research}
          selectedId={selectedId}
          statsById={statsById}
          totalStats={totalStats}
          onSelect={setSelectedId}
          onAdd={startAdd}
          onRename={startRename}
          onDelete={(node) => void deleteNode(node)}
          onMove={(id, parentId, index) => void moveNode(id, parentId, index)}
          onOpenResearch={openResearch}
          isCollapsed={leftCollapsed}
          onToggle={() => setLeftOpen((value) => !value)}
        />

        <section className="center-stage" data-tour="editor">
          {selectedNode ? (
            <EditorPane
              node={selectedNode}
              document={selectedDocument}
              stats={selectedStats}
              bookWords={totalStats.words}
              meta={project.meta}
              outline={project.outline}
              references={project.references}
              zen={focusMode}
              typewriter={typewriter}
              highlightActive={highlightActive}
              dimOpacity={settings.dimOpacity}
              typewriterOffset={settings.typewriterOffset}
              spellcheck={settings.spellcheck}
              spellcheckLanguage={settings.spellcheckLanguage}
              smartQuotes={settings.smartQuotes}
              smartEllipsis={settings.smartEllipsis}
              smartDash={settings.smartDash}
              onToggleTypewriter={() => setTypewriter((value) => !value)}
              onToggleHighlight={() => setHighlightActive((value) => !value)}
              onDocChange={handleDocChange}
              onTitleChange={handleTitleChange}
              onOpenDesign={() => setShowDesign(true)}
              onAddChild={startAdd}
            />
          ) : (
            <div className="empty-workspace">
              <BookOpen size={28} strokeWidth={1.4} />
              <h2>Empieza por la estructura</h2>
              <p>Añade una parte, un capítulo o una escena y escribe sin salir de tu libro.</p>
              <button type="button" className="btn btn-primary" onClick={() => startAdd(null)}><Plus size={15} /> Añadir capítulo</button>
            </div>
          )}
        </section>

        <aside
          className={`inspector ${rightCollapsed ? 'is-collapsed' : ''}`}
          aria-label="Panel de información"
          data-tour="inspector"
        >
          <button
            type="button"
            className="panel-tab panel-tab-right"
            title={rightCollapsed ? 'Mostrar inspector' : 'Ocultar inspector'}
            aria-label={rightCollapsed ? 'Mostrar inspector' : 'Ocultar inspector'}
            aria-expanded={!rightCollapsed}
            onClick={() => setRightOpen((value) => !value)}
          >
            {rightCollapsed ? <ChevronLeft size={14} /> : <ChevronRight size={14} />}
          </button>
          <div className="inspector-inner">
          <div className="inspector-heading">
            <span className="panel-kicker">Libro</span>
            <span className="inspector-path" title={project.root}>{fileStem(project.root)}</span>
          </div>
            <div className="inspector-tabs" role="tablist" aria-label="Secciones del inspector">
              {([
                ['libro', 'Libro'],
                ['investigacion', 'Investigación'],
                ['bibliografia', 'Bibliografía'],
              ] as const).map(([id, label]) => (
                <button
                  key={id}
                  type="button"
                  role="tab"
                  aria-selected={inspectorTab === id}
                  className={`inspector-tab ${inspectorTab === id ? 'is-active' : ''}`}
                  onClick={() => setInspectorTab(id)}
                >
                  {label}
                </button>
              ))}
            </div>
            <div className="inspector-body">
              {inspectorTab === 'libro' && (
                <>
                  <section className="inspector-section">
                    <div className="inspector-section-head"><span>Progreso</span><span className="muted">estimado</span></div>
                    <strong className="inspector-word-count">{formatNumber(totalStats.words)}</strong>
                    <span className="inspector-caption">palabras en el manuscrito</span>
                    <div className="inspector-rule" />
                    <div className="stat-line"><span>Capítulos y escenas</span><strong>{countWritingNodes(project.outline.nodes)}</strong></div>
                    <div className="stat-line"><span>Párrafos</span><strong>{formatNumber(totalStats.paragraphs)}</strong></div>
                    <div className="stat-line"><span>Lectura aproximada</span><strong>{totalStats.reading_minutes} min</strong></div>
                  </section>
                  <section className="inspector-section preview-section">
                    <div className="inspector-section-head"><span>Composición</span><button type="button" className="text-action" onClick={() => void refreshPreview()} disabled={previewLoading}>
                      <RefreshCw size={13} className={previewLoading ? 'spin' : ''} /> {preview ? 'Actualizar' : 'Vista previa'}
                    </button></div>
                    {previewLoading ? (
                      <div className="preview-placeholder"><RefreshCw size={16} className="spin" /><span>Componiendo páginas…</span></div>
                    ) : preview?.pages[0] ? (
                      <button type="button" className="preview-page" onClick={() => toast.push('info', `${preview.total_pages} páginas · composición Typst`)} title="Vista previa compuesta con Typst">
                        <img src={preview.pages[0].data_url} alt="Primera página del libro" />
                      </button>
                    ) : (
                      <div className="preview-placeholder"><span className="preview-page-glyph">Aa</span><span>Typst compone el libro al solicitar la vista previa.</span></div>
                    )}
                    {preview && <p className="preview-meta">{preview.total_pages} páginas · {preview.compile_ms} ms</p>}
                  </section>
                </>
              )}
              {inspectorTab === 'investigacion' && (
                <section className="inspector-section research-section">
                  <div className="inspector-section-head"><span>Investigación</span><span className="muted">{project.research.length} fichas</span></div>
                  <ResearchPanel
                    research={project.research}
                    onChanged={handleResearchChanged}
                    focusId={researchFocusId}
                    onFocusConsumed={() => setResearchFocusId(null)}
                  />
                </section>
              )}
              {inspectorTab === 'bibliografia' && (
                <section className="inspector-section references-section">
                  <div className="inspector-section-head"><span>Bibliografía</span><span className="muted">{project.references.length} fuentes</span></div>
                  <ReferencesPanel references={project.references} onChanged={handleReferencesChanged} />
                </section>
              )}
            </div>
            <div className="inspector-bottom">
              <span><Check size={13} /> Archivos en tu equipo</span>
              <button type="button" className="text-action" onClick={() => void browseProject()}><FolderOpen size={13} /> Abrir otro libro</button>
            </div>
          </div>
        </aside>
      </div>

      <footer className="statusbar">
        <span>{project.meta.project.template_id.replaceAll('_', ' ')}</span>
        <span className="status-separator">·</span>
        <span>{project.root}</span>
        <button type="button" className="status-focus" data-tour="focus" onClick={() => setFocusMode((value) => !value)}>
          {focusMode ? 'Salir del enfoque · Esc' : 'Modo enfoque'}
        </button>
      </footer>

      {showAdd && (
        <Modal title="Añadir a la estructura" subtitle="Elige el tipo de elemento y asígnale un título." onClose={() => setShowAdd(false)} width={500} footer={
          <div className="modal-foot-actions"><button type="button" className="btn btn-ghost" onClick={() => setShowAdd(false)}>Cancelar</button><button type="submit" form="add-node-form" className="btn btn-primary"><FilePlus2 size={15} /> Añadir</button></div>
        }>
          <form id="add-node-form" className="form-stack" onSubmit={(event) => void addNode(event)}>
            <label className="field"><span className="field-label">Tipo</span><select value={addKind} onChange={(event) => {
              const kind = event.target.value as NodeKind;
              setAddKind(kind);
              setAddTitle(KIND_DEFAULT_TITLE[kind]);
            }}>{allowedChildren(addParentId && project ? findNode(project.outline, addParentId)?.kind ?? null : null).map((kind) => <option key={kind} value={kind}>{KIND_LABEL[kind]}</option>)}</select></label>
            <label className="field"><span className="field-label">Título</span><input data-autofocus value={addTitle} onChange={(event) => setAddTitle(event.target.value)} placeholder={KIND_LABEL[addKind]} maxLength={200} /></label>
          </form>
        </Modal>
      )}

      {renameTarget && (
        <Modal title="Renombrar elemento" onClose={() => setRenameTarget(null)} width={440} footer={
          <div className="modal-foot-actions"><button type="button" className="btn btn-ghost" onClick={() => setRenameTarget(null)}>Cancelar</button><button type="submit" form="rename-node-form" className="btn btn-primary">Guardar</button></div>
        }>
          <form id="rename-node-form" className="form-stack" onSubmit={(event) => void saveRename(event)}>
            <label className="field"><span className="field-label">Título</span><input data-autofocus value={renameTitle} onChange={(event) => setRenameTitle(event.target.value)} maxLength={200} /></label>
          </form>
        </Modal>
      )}

      {showDesign && (
        <DesignModal
          meta={project.meta}
          fonts={project.fonts}
          onClose={() => setShowDesign(false)}
          onSaved={(meta) => {
            setProject((current) => current ? { ...current, meta } : current);
            setPreview(null);
            setRecents(addRecent({
              path: project.root,
              title: meta.book.title,
              author: meta.book.author,
              folder_name: project.folder_name,
              template_id: meta.project.template_id,
              opened_at: new Date().toISOString(),
            }));
            setShowDesign(false);
            toast.push('success', 'Diseño del libro guardado');
          }}
        />
      )}

      {showSettings && (
        <SettingsModal
          onClose={() => setShowSettings(false)}
          onReplayTour={() => {
            setShowSettings(false);
            tourSeen.current = false;
            startTour();
          }}
        />
      )}

      {tourActive && <Tour onFinish={finishTour} />}
    </main>
    </>
  );
}

function removeBranch(nodes: OutlineNode[], id: string): OutlineNode[] {
  return nodes.filter((node) => node.id !== id).map((node) => ({ ...node, children: removeBranch(node.children, id) }));
}

function countWritingNodes(nodes: OutlineNode[]): number {
  return nodes.reduce((count, node) => count + (node.kind === 'chapter' || node.kind === 'scene' ? 1 : 0) + countWritingNodes(node.children), 0);
}

function nodeIdsInBranch(node: OutlineNode): string[] {
  return [node.id, ...node.children.flatMap(nodeIdsInBranch)];
}
