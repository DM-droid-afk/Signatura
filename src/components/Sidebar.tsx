import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type DragEvent,
  type KeyboardEvent,
  type MouseEvent,
  type ReactNode,
} from 'react';
import {
  BookOpen,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  EyeOff,
  FilePlus,
  FileText,
  GripVertical,
  Image as ImageIcon,
  Layers,
  List,
  NotebookPen,
  Pencil,
  PenLine,
  Plus,
  Quote,
  Search,
  Trash2,
  X,
} from 'lucide-react';
import type { DocStats, Outline, OutlineNode, ProseDoc, ResearchCard } from '../types';
import { allowedChildren, allowedUnder, hasDocument, researchTitle, uiTitle } from '../types';
import { containsId, findNode, findParent } from '../lib/tree';
import { globalSearch, searchResearch } from '../lib/search';
import { formatNumber } from '../lib/stats';

interface SidebarProps {
  outline: Outline;
  documents: Record<string, ProseDoc>;
  research: ResearchCard[];
  selectedId: string | null;
  statsById: Record<string, DocStats>;
  totalStats: DocStats;
  onSelect: (id: string) => void;
  onAdd: (parentId: string | null) => void;
  onRename: (node: OutlineNode) => void;
  onDelete: (node: OutlineNode) => void;
  onMove: (id: string, parentId: string | null, index: number) => void;
  onOpenResearch: (id: string) => void;
  /** Si el panel está colapsado (controla la pestaña lateral). */
  isCollapsed: boolean;
  onToggle: () => void;
}

type DropZone = 'before' | 'after' | 'inside';

interface DropTarget {
  id: string;
  zone: DropZone;
}

const KIND_ICON: Record<OutlineNode['kind'], ReactNode> = {
  part: <Layers size={14} />,
  chapter: <BookOpen size={14} />,
  scene: <PenLine size={13} />,
  appendix: <FilePlus size={14} />,
  cover: <ImageIcon size={14} />,
  copyright: <FileText size={14} />,
  dedication: <Quote size={13} />,
  epigraph: <Quote size={13} />,
  preface: <FileText size={14} />,
  toc: <List size={14} />,
};

export function Sidebar({
  outline,
  documents,
  research,
  selectedId,
  statsById,
  totalStats,
  onSelect,
  onAdd,
  onRename,
  onDelete,
  onMove,
  onOpenResearch,
  isCollapsed,
  onToggle,
}: SidebarProps) {
  const [query, setQuery] = useState('');
  const [collapsed, setCollapsed] = useState<Set<string>>(() => new Set());
  const [draggingId, setDraggingId] = useState<string | null>(null);
  const [dropTarget, setDropTarget] = useState<DropTarget | null>(null);
  const rowRefs = useRef(new Map<string, HTMLDivElement>());

  const hits = useMemo(
    () => globalSearch(outline, documents, query, 40),
    [outline, documents, query],
  );
  const researchHits = useMemo(
    () => searchResearch(research, query),
    [research, query],
  );
  const searching = query.trim().length > 0;

  // Al cambiar de nodo (por ejemplo al crear uno nuevo), expandimos sus
  // ancestros y lo hacemos visible en el árbol.
  useEffect(() => {
    if (!selectedId) return;
    const stack: string[] = [];
    const findAncestors = (nodes: OutlineNode[]): boolean => {
      for (const node of nodes) {
        if (node.id === selectedId) return true;
        if (findAncestors(node.children)) {
          stack.push(node.id);
          return true;
        }
      }
      return false;
    };
    findAncestors(outline.nodes);
    if (stack.length > 0) {
      setCollapsed((current) => {
        if (!stack.some((id) => current.has(id))) return current;
        const next = new Set(current);
        stack.forEach((id) => next.delete(id));
        return next;
      });
    }
    const frame = requestAnimationFrame(() => {
      rowRefs.current.get(selectedId)?.scrollIntoView({ block: 'nearest' });
    });
    return () => cancelAnimationFrame(frame);
  }, [selectedId, outline.nodes]);

  const toggleCollapsed = useCallback((id: string) => {
    setCollapsed((current) => {
      const next = new Set(current);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }, []);

  /** Calcula el destino real de un soltar, o null si no es válido. */
  const computeTarget = useCallback(
    (draggedId: string, targetId: string, zone: DropZone): { parentId: string | null; index: number; noop: boolean } | null => {
      const dragged = findNode(outline, draggedId);
      const target = findNode(outline, targetId);
      if (!dragged || !target || draggedId === targetId) return null;
      // Nada puede caer dentro de su propia rama.
      if (containsId(dragged, targetId)) return null;

      const current = findParent(outline, draggedId);

      if (zone === 'inside') {
        if (!allowedUnder(dragged.kind, target.kind)) return null;
        if (!allowedChildren(target.kind).includes(dragged.kind)) return null;
        const index = target.children.length;
        const sameParent = current?.parent?.id === target.id;
        return { parentId: target.id, index, noop: sameParent && current?.index === index };
      }

      const targetLoc = findParent(outline, targetId);
      if (!targetLoc) return null;
      const parentNode = targetLoc.parent;
      const parentId = parentNode?.id ?? null;
      if (parentNode && (parentNode.id === draggedId || containsId(dragged, parentNode.id))) {
        return null;
      }
      if (!allowedUnder(dragged.kind, parentNode?.kind ?? null)) return null;
      // No permitir tipos únicos duplicados en la raíz por arrastre.
      let index = zone === 'before' ? targetLoc.index : targetLoc.index + 1;
      const sameParent = (current?.parent?.id ?? null) === parentId;
      if (sameParent && current && current.index < index) index -= 1;
      const noop = sameParent && current ? current.index === index : false;
      return { parentId, index, noop };
    },
    [outline],
  );

  const resolveDrop = useCallback(
    (draggedId: string, targetId: string, zone: DropZone) => {
      const result = computeTarget(draggedId, targetId, zone);
      if (!result || result.noop) return null;
      return result;
    },
    [computeTarget],
  );

  const clearDrag = useCallback(() => {
    setDraggingId(null);
    setDropTarget(null);
  }, []);

  const handleDragStart = (event: DragEvent<HTMLDivElement>, node: OutlineNode) => {
    event.stopPropagation();
    event.dataTransfer.effectAllowed = 'move';
    event.dataTransfer.setData('application/x-signatura-node', node.id);
    event.dataTransfer.setData('text/plain', node.id);
    setDraggingId(node.id);
  };

  const handleDragOver = (event: DragEvent<HTMLDivElement>, node: OutlineNode) => {
    if (!draggingId || draggingId === node.id) return;
    const rect = event.currentTarget.getBoundingClientRect();
    const ratio = rect.height > 0 ? (event.clientY - rect.top) / rect.height : 0.5;
    const canContain = allowedChildren(node.kind).length > 0;
    const zone: DropZone = canContain
      ? ratio < 0.28
        ? 'before'
        : ratio > 0.72
          ? 'after'
          : 'inside'
      : ratio < 0.5
        ? 'before'
        : 'after';
    const resolved = resolveDrop(draggingId, node.id, zone);
    if (!resolved) {
      if (dropTarget) setDropTarget(null);
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    event.dataTransfer.dropEffect = 'move';
    if (!dropTarget || dropTarget.id !== node.id || dropTarget.zone !== zone) {
      setDropTarget({ id: node.id, zone });
    }
  };

  const handleDrop = (event: DragEvent<HTMLDivElement>, node: OutlineNode) => {
    event.preventDefault();
    event.stopPropagation();
    const draggedId =
      draggingId || event.dataTransfer.getData('application/x-signatura-node') || '';
    const target = dropTarget && dropTarget.id === node.id ? dropTarget : null;
    if (draggedId && target) {
      const resolved = resolveDrop(draggedId, node.id, target.zone);
      if (resolved) onMove(draggedId, resolved.parentId, resolved.index);
    }
    clearDrag();
  };

  const stop = (event: MouseEvent) => event.stopPropagation();

  const renderNode = (node: OutlineNode, depth: number): ReactNode => {
    const isCollapsed = collapsed.has(node.id);
    const hasChildren = node.children.length > 0;
    const selected = selectedId === node.id;
    const drop = dropTarget?.id === node.id ? dropTarget.zone : null;
    const words = statsById[node.id]?.words ?? 0;
    const canAddChild = allowedChildren(node.kind).length > 0;
    const emptyScene = node.kind === 'scene' && node.title.trim() === '';

    return (
      <div key={node.id} className="tree-branch" role="none">
        <div
          ref={(element) => {
            if (element) rowRefs.current.set(node.id, element);
            else rowRefs.current.delete(node.id);
          }}
          role="treeitem"
          aria-selected={selected}
          aria-expanded={hasChildren ? !isCollapsed : undefined}
          tabIndex={selected ? 0 : -1}
          draggable
          className={[
            'tree-row',
            `kind-${node.kind}`,
            selected ? 'is-selected' : '',
            !node.include_in_export ? 'is-excluded' : '',
            draggingId === node.id ? 'is-dragging' : '',
            drop ? `drop-${drop}` : '',
          ]
            .filter(Boolean)
            .join(' ')}
          style={{ paddingLeft: `${depth * 15 + 8}px` }}
          onClick={() => onSelect(node.id)}
          onKeyDown={(event: KeyboardEvent<HTMLDivElement>) => {
            if (event.key === 'Enter' || event.key === ' ') {
              event.preventDefault();
              onSelect(node.id);
            } else if (event.key === 'ArrowRight' && hasChildren) {
              if (isCollapsed) toggleCollapsed(node.id);
            } else if (event.key === 'ArrowLeft' && hasChildren) {
              if (!isCollapsed) toggleCollapsed(node.id);
            }
          }}
          onDragStart={(event) => handleDragStart(event, node)}
          onDragEnd={clearDrag}
          onDragLeave={(event) => {
            event.stopPropagation();
            if (dropTarget?.id === node.id) {
              const related = event.relatedTarget as Node | null;
              if (!related || !event.currentTarget.contains(related)) {
                setDropTarget((current) => (current?.id === node.id ? null : current));
              }
            }
          }}
          onDragOver={(event) => handleDragOver(event, node)}
          onDrop={(event) => handleDrop(event, node)}
        >
          <span className="tree-grip" aria-hidden>
            <GripVertical size={12} />
          </span>
          <button
            type="button"
            className={`tree-chevron ${hasChildren ? '' : 'is-leaf'}`}
            tabIndex={-1}
            aria-label={isCollapsed ? 'Expandir' : 'Contraer'}
            onClick={(event) => {
              event.stopPropagation();
              if (hasChildren) toggleCollapsed(node.id);
            }}
          >
            {hasChildren ? (
              isCollapsed ? (
                <ChevronRight size={13} />
              ) : (
                <ChevronDown size={13} />
              )
            ) : (
              <span className="tree-dot" />
            )}
          </button>
          <span className="tree-icon" aria-hidden>
            {KIND_ICON[node.kind]}
          </span>
          <span
            className={`tree-title ${emptyScene ? 'is-placeholder' : ''}`}
            title={uiTitle(node)}
          >
            {uiTitle(node)}
          </span>
          {!node.include_in_export && (
            <span className="tree-excluded" title="Excluido de la exportación">
              <EyeOff size={11} />
            </span>
          )}
          {words > 0 && hasDocument(node.kind) && (
            <span className="tree-words">{formatNumber(words)}</span>
          )}
          <span className="tree-actions" onClick={stop}>
            {canAddChild && (
              <button
                type="button"
                className="tree-action"
                title={
                  node.kind === 'part'
                    ? 'Añadir capítulo o escena dentro'
                    : 'Añadir escena dentro'
                }
                aria-label={`Añadir dentro de ${uiTitle(node)}`}
                onClick={(event) => {
                  event.stopPropagation();
                  onAdd(node.id);
                }}
              >
                <Plus size={13} />
              </button>
            )}
            <button
              type="button"
              className="tree-action"
              title="Renombrar"
              aria-label={`Renombrar ${uiTitle(node)}`}
              onClick={(event) => {
                event.stopPropagation();
                onRename(node);
              }}
            >
              <Pencil size={12} />
            </button>
            <button
              type="button"
              className="tree-action danger"
              title="Eliminar"
              aria-label={`Eliminar ${uiTitle(node)}`}
              onClick={(event) => {
                event.stopPropagation();
                onDelete(node);
              }}
            >
              <Trash2 size={12} />
            </button>
          </span>
        </div>
        {hasChildren && !isCollapsed && (
          <div role="group" className="tree-children">
            {node.children.map((child) => renderNode(child, depth + 1))}
          </div>
        )}
      </div>
    );
  };

  return (
    <aside
      className={`sidebar ${isCollapsed ? 'is-collapsed' : ''}`}
      aria-label="Estructura del libro"
      data-tour="sidebar"
    >
      <button
        type="button"
        className="panel-tab panel-tab-left"
        title={isCollapsed ? 'Mostrar estructura' : 'Ocultar estructura'}
        aria-label={isCollapsed ? 'Mostrar estructura' : 'Ocultar estructura'}
        aria-expanded={!isCollapsed}
        onClick={onToggle}
      >
        {isCollapsed ? <ChevronRight size={14} /> : <ChevronLeft size={14} />}
      </button>
      {/* Envoltorio con recorte propio: la pestaña queda fuera del recuadro del panel. */}
      <div className="sidebar-inner">
        <div className="sidebar-header">
        <span className="panel-kicker">Estructura</span>
        <button
          type="button"
          className="icon-btn"
          title="Añadir elemento a la raíz"
          aria-label="Añadir elemento a la raíz"
          onClick={() => onAdd(null)}
        >
          <Plus size={16} />
        </button>
      </div>

      <div className="sidebar-search">
        <Search size={14} className="sidebar-search-icon" aria-hidden />
        <input
          type="search"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === 'Escape') setQuery('');
          }}
          placeholder="Buscar en el libro…"
          aria-label="Buscar en títulos, texto y notas"
          spellCheck={false}
        />
        {query && (
          <button
            type="button"
            className="sidebar-search-clear"
            aria-label="Limpiar búsqueda"
            onClick={() => setQuery('')}
          >
            <X size={13} />
          </button>
        )}
      </div>

      <div className="sidebar-body">
        {searching ? (
          hits.length === 0 && researchHits.length === 0 ? (
            <p className="sidebar-empty">
              Sin resultados para «{query.trim()}».
            </p>
          ) : (
            <div className="search-results" role="list">
              <p className="search-count">
                {hits.length + researchHits.length}{' '}
                {hits.length + researchHits.length === 1 ? 'resultado' : 'resultados'}
              </p>
              {hits.map((hit) => (
                <button
                  key={hit.node.id}
                  type="button"
                  role="listitem"
                  className="search-hit"
                  onClick={() => {
                    onSelect(hit.node.id);
                    setQuery('');
                  }}
                >
                  <span className="search-hit-head">
                    <span className="tree-icon" aria-hidden>
                      {KIND_ICON[hit.node.kind]}
                    </span>
                    <span className="search-hit-title">
                      {hit.where === 'title' && hit.node.title.trim() === ''
                        ? uiTitle(hit.node)
                        : hit.node.title.trim() || uiTitle(hit.node)}
                    </span>
                    {hit.where === 'notes' && <span className="search-hit-tag">Nota</span>}
                  </span>
                  {hit.path.length > 0 && (
                    <span className="search-hit-path">{hit.path.join(' › ')}</span>
                  )}
                  {hit.snippet && <span className="search-hit-snippet">{hit.snippet}</span>}
                </button>
              ))}
              {researchHits.length > 0 && (
                <p className="search-group-label">Fichas de investigación</p>
              )}
              {researchHits.map((hit) => (
                <button
                  key={hit.card.id}
                  type="button"
                  role="listitem"
                  className="search-hit"
                  onClick={() => {
                    onOpenResearch(hit.card.id);
                    setQuery('');
                  }}
                >
                  <span className="search-hit-head">
                    <span className="tree-icon" aria-hidden>
                      <NotebookPen size={13} />
                    </span>
                    <span className="search-hit-title">{researchTitle(hit.card)}</span>
                    <span className="search-hit-tag">Ficha</span>
                  </span>
                  {hit.snippet && <span className="search-hit-snippet">{hit.snippet}</span>}
                </button>
              ))}
            </div>
          )
        ) : outline.nodes.length === 0 ? (
          <div className="sidebar-empty">
            <p>El libro aún no tiene estructura.</p>
            <button type="button" className="btn btn-secondary btn-sm" onClick={() => onAdd(null)}>
              <Plus size={14} /> Añadir el primero
            </button>
          </div>
        ) : (
          <div
            className="tree"
            role="tree"
            aria-label="Partes, capítulos y escenas"
            onDragLeave={(event) => {
              if (!event.currentTarget.contains(event.relatedTarget as Node | null)) {
                setDropTarget(null);
              }
            }}
          >
            {outline.nodes.map((node) => renderNode(node, 0))}
          </div>
        )}
      </div>

        <div className="sidebar-footer">
          <span>
            {formatNumber(totalStats.words)} palabras
          </span>
          <span className="sidebar-footer-sep">·</span>
          <span>
            {totalStats.reading_minutes > 0
              ? `${formatNumber(totalStats.reading_minutes)} min de lectura`
              : 'sin texto aún'}
          </span>
        </div>
      </div>
    </aside>
  );
}
