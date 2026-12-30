// Tipos y utilidades de notas (al pie y finales) compartidos entre la
// extensión TipTap, su vista y el panel del editor.
//
// El cuerpo de la nota vive en el atributo `body` del nodo `noteReference`,
// por lo que viaja dentro del JSON de ProseMirror (chapters/{id}.json) sin
// conversiones lossy y se numera solo al componer con Typst.

import type { Editor } from '@tiptap/react';

export type NoteKind = 'footnote' | 'endnote';

export interface NoteReferenceAttrs {
  id: string;
  kind: NoteKind;
  body: string;
}

/** Datos que el editor necesita para abrir el panel de una nota. */
export interface NoteReferenceInfo extends NoteReferenceAttrs {
  pos: number;
  /** Número visible (1-based) dentro del documento actual. */
  index: number;
}

export interface NoteReferenceOptions {
  onOpen: (note: NoteReferenceInfo) => void;
  HTMLAttributes: Record<string, unknown>;
}

/** Normaliza el tipo de nota guardado en los atributos del nodo. */
export function noteKindOf(node: { attrs: Record<string, unknown> }): NoteKind {
  return node.attrs.kind === 'endnote' ? 'endnote' : 'footnote';
}

/** Cuenta las notas del mismo tipo hasta `pos` (incluida la de `pos`). */
export function countNotesUpTo(editor: Editor, pos: number, kind: NoteKind): number {
  let count = 0;
  editor.state.doc.descendants((node, nodePos) => {
    if (
      nodePos <= pos &&
      node.type.name === 'noteReference' &&
      noteKindOf(node) === kind
    ) {
      count += 1;
    }
  });
  return Math.max(count, 1);
}

/** Busca la posición actual de una nota por su id estable. */
export function findNotePosition(editor: Editor, id: string): number | null {
  let found: number | null = null;
  editor.state.doc.descendants((node, nodePos) => {
    if (found === null && node.type.name === 'noteReference' && node.attrs.id === id) {
      found = nodePos;
    }
  });
  return found;
}
