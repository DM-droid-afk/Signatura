// Utilidades puras sobre el árbol del libro y los documentos ProseMirror.

import type { NodeKind, Outline, OutlineNode, ProseDoc, ProseNode } from '../types';
import { hasDocument } from '../types';

export function findNode(outline: Outline, id: string | null): OutlineNode | null {
  if (!id) return null;
  const rec = (nodes: OutlineNode[]): OutlineNode | null => {
    for (const node of nodes) {
      if (node.id === id) return node;
      const found = rec(node.children);
      if (found) return found;
    }
    return null;
  };
  return rec(outline.nodes);
}

export function findPath(outline: Outline, id: string | null): OutlineNode[] {
  if (!id) return [];
  const rec = (nodes: OutlineNode[], trail: OutlineNode[]): OutlineNode[] | null => {
    for (const node of nodes) {
      const next = [...trail, node];
      if (node.id === id) return next;
      const found = rec(node.children, next);
      if (found) return found;
    }
    return null;
  };
  return rec(outline.nodes, []) ?? [];
}

export function containsId(node: OutlineNode, id: string): boolean {
  return node.id === id || node.children.some((child) => containsId(child, id));
}

export function findParent(
  outline: Outline,
  id: string,
): { parent: OutlineNode | null; siblings: OutlineNode[]; index: number } | null {
  const rec = (
    nodes: OutlineNode[],
    parent: OutlineNode | null,
  ): { parent: OutlineNode | null; siblings: OutlineNode[]; index: number } | null => {
    for (let i = 0; i < nodes.length; i++) {
      if (nodes[i].id === id) return { parent, siblings: nodes, index: i };
      const found = rec(nodes[i].children, nodes[i]);
      if (found) return found;
    }
    return null;
  };
  return rec(outline.nodes, null);
}

/** Devuelve un árbol nuevo con el nodo `id` transformado por `fn`. */
export function mapNode(
  outline: Outline,
  id: string,
  fn: (node: OutlineNode) => OutlineNode,
): Outline {
  const rec = (nodes: OutlineNode[]): OutlineNode[] =>
    nodes.map((node) => {
      if (node.id === id) return fn(node);
      if (node.children.length === 0) return node;
      const children = rec(node.children);
      return children === node.children ? node : { ...node, children };
    });
  return { ...outline, nodes: rec(outline.nodes) };
}

/** Actualiza título, notas o inclusión en una copia inmutable del árbol. */
export function updateNode(
  outline: Outline,
  id: string,
  patch: Partial<Pick<OutlineNode, 'title' | 'notes' | 'include_in_export'>>,
): Outline {
  return mapNode(outline, id, (node) => ({ ...node, ...patch }));
}

/** Elimina un nodo (y su rama) devolviendo un árbol nuevo. */
export function removeNode(outline: Outline, id: string): Outline {
  const rec = (nodes: OutlineNode[]): OutlineNode[] =>
    nodes
      .filter((node) => node.id !== id)
      .map((node) =>
        node.children.length > 0 ? { ...node, children: rec(node.children) } : node,
      );
  return { ...outline, nodes: rec(outline.nodes) };
}

/** Recorrido en profundidad con profundidad y si la rama se exporta. */
export function walkOutline(
  nodes: OutlineNode[],
  visit: (node: OutlineNode, depth: number, parent: OutlineNode | null) => void,
  depth = 0,
  parent: OutlineNode | null = null,
): void {
  for (const node of nodes) {
    visit(node, depth, parent);
    walkOutline(node.children, visit, depth + 1, node);
  }
}

/** Primer nodo editable recomendado al abrir un libro. */
export function defaultSelection(outline: Outline): string | null {
  let preferred: string | null = null;
  let firstEditable: string | null = null;
  walkOutline(outline.nodes, (node) => {
    if (!node.include_in_export) return;
    if (
      preferred === null &&
      (node.kind === 'chapter' || node.kind === 'scene' || node.kind === 'appendix')
    ) {
      preferred = node.id;
    }
    if (firstEditable === null && hasDocument(node.kind)) {
      firstEditable = node.id;
    }
  });
  return preferred ?? firstEditable;
}

/** Ids de documentos contenidos en una rama. */
export function docIdsInBranch(node: OutlineNode): string[] {
  const out: string[] = [];
  const rec = (current: OutlineNode) => {
    if (hasDocument(current.kind)) out.push(current.id);
    current.children.forEach(rec);
  };
  rec(node);
  return out;
}

/** Texto plano de un documento ProseMirror, con saltos entre bloques. */
export function plainText(doc: ProseDoc | undefined): string {
  if (!doc) return '';
  const parts: string[] = [];
  const rec = (nodes: ProseNode[] | undefined) => {
    if (!nodes) return;
    for (const node of nodes) {
      if (node.text) parts.push(node.text);
      if (node.content && node.content.length > 0) {
        rec(node.content);
        if (
          node.type === 'paragraph' ||
          node.type === 'heading' ||
          node.type === 'codeBlock' ||
          node.type === 'blockquote' ||
          node.type === 'tableRow'
        ) {
          parts.push('\n');
        }
      } else if (node.type === 'paragraph' || node.type === 'heading') {
        parts.push('\n');
      } else if (node.type === 'hardBreak') {
        parts.push('\n');
      }
    }
  };
  rec(doc.content);
  return parts.join('');
}

/** ¿Está el documento vacío (sin texto visible)? */
export function isDocEmpty(doc: ProseDoc | undefined): boolean {
  if (!doc) return true;
  return plainText(doc).trim().length === 0;
}

/** Etiqueta readable del idioma del libro. */
export const LANGUAGES: { code: string; label: string }[] = [
  { code: 'es', label: 'Español' },
  { code: 'en', label: 'Inglés' },
  { code: 'fr', label: 'Francés' },
  { code: 'de', label: 'Alemán' },
  { code: 'it', label: 'Italiano' },
  { code: 'pt', label: 'Portugués' },
  { code: 'ca', label: 'Catalán' },
  { code: 'gl', label: 'Gallego' },
  { code: 'eu', label: 'Euskera' },
];

export const PAGE_SIZES: { id: import('../types').PageSize; label: string }[] = [
  { id: 'kdp5_5x8_5', label: '5,5 × 8,5 pulg. (bolsillo)' },
  { id: 'kdp5x8', label: '5 × 8 pulg.' },
  { id: 'kdp5_25x8', label: '5,25 × 8 pulg.' },
  { id: 'kdp6x9', label: '6 × 9 pulg.' },
  { id: 'kdp7x10', label: '7 × 10 pulg.' },
  { id: 'a5', label: 'A5 · 148 × 210 mm' },
  { id: 'half_letter', label: 'Media carta · 5,5 × 8,5 pulg.' },
  { id: 'a4', label: 'A4 · 210 × 297 mm' },
  { id: 'letter', label: 'Carta · 8,5 × 11 pulg.' },
  { id: 'custom', label: 'Personalizado…' },
];

export const HEADER_MODES: { id: import('../types').HeaderMode; label: string }[] = [
  { id: 'book_title', label: 'Título del libro' },
  { id: 'chapter_title', label: 'Título del capítulo' },
  { id: 'blank', label: 'En blanco' },
];

export const COVER_BACKGROUNDS: {
  id: import('../types').CoverBackground;
  label: string;
  paper: string;
  ink: string;
  accent: string;
}[] = [
  { id: 'ink', label: 'Tinta', paper: '#1c2220', ink: '#f1ebdf', accent: '#c8a27c' },
  { id: 'paper', label: 'Papel', paper: '#f2ecdf', ink: '#27231e', accent: '#8b4a32' },
  { id: 'oxblood', label: 'Burdeos', paper: '#4a211b', ink: '#f4e9dc', accent: '#d9b38c' },
  { id: 'forest', label: 'Bosque', paper: '#1f332c', ink: '#f0eadc', accent: '#cbb27a' },
  { id: 'slate', label: 'Pizarra', paper: '#1f2833', ink: '#eef0f2', accent: '#c7a576' },
];

/** Tipos de nodo permitidos como hijos de un padre. */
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
