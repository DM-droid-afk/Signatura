// Extensión TipTap para notas al pie y notas finales.
// El nodo es un átomo inline: su texto se edita desde el panel contextual
// del editor y se numera automáticamente al componer el PDF con Typst.

import { Node, mergeAttributes } from '@tiptap/core';
import { ReactNodeViewRenderer } from '@tiptap/react';
import { NoteReferenceView } from '../components/NoteReferenceView';
import type { NoteReferenceOptions } from './notes';

export const NoteReference = Node.create<NoteReferenceOptions>({
  name: 'noteReference',
  group: 'inline',
  inline: true,
  atom: true,
  selectable: true,
  draggable: false,

  addOptions() {
    return {
      onOpen: () => undefined,
      HTMLAttributes: {},
    };
  },

  addAttributes() {
    return {
      id: {
        default: null,
        parseHTML: (element) => element.getAttribute('data-note-id'),
        renderHTML: (attributes) =>
          attributes.id ? { 'data-note-id': attributes.id } : {},
      },
      kind: {
        default: 'footnote',
        parseHTML: (element) =>
          element.getAttribute('data-note-kind') === 'endnote' ? 'endnote' : 'footnote',
        renderHTML: (attributes) => ({
          'data-note-kind': attributes.kind === 'endnote' ? 'endnote' : 'footnote',
        }),
      },
      body: {
        default: '',
        parseHTML: (element) => element.getAttribute('data-note-body') ?? '',
        renderHTML: (attributes) => ({ 'data-note-body': attributes.body ?? '' }),
      },
    };
  },

  parseHTML() {
    return [{ tag: 'sup[data-note-id]' }];
  },

  renderHTML({ HTMLAttributes }) {
    return [
      'sup',
      mergeAttributes(this.options.HTMLAttributes, HTMLAttributes, {
        class: 'note-ref-fallback',
      }),
      '*',
    ];
  },

  addNodeView() {
    return ReactNodeViewRenderer(NoteReferenceView);
  },
});
