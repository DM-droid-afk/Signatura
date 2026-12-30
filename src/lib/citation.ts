// Extensión TipTap para citas bibliográficas.
//
// El nodo es un átomo inline que guarda la `key` de la fuente citada. El texto
// de la cita y la bibliografía se componen con el estilo del libro al exportar
// (signatura-core), no en el editor.

import { Node, mergeAttributes } from '@tiptap/core';

export const Citation = Node.create({
  name: 'citation',
  group: 'inline',
  inline: true,
  atom: true,
  selectable: true,
  draggable: false,

  addAttributes() {
    return {
      key: {
        default: null,
        parseHTML: (element) => element.getAttribute('data-citation-key'),
        renderHTML: (attributes) =>
          attributes.key ? { 'data-citation-key': attributes.key } : {},
      },
    };
  },

  parseHTML() {
    return [{ tag: 'span[data-citation-key]' }];
  },

  renderHTML({ HTMLAttributes }) {
    return [
      'span',
      mergeAttributes(HTMLAttributes, { class: 'citation-ref' }),
      HTMLAttributes.key ?? '',
    ];
  },
});
