// Extensión TipTap para imágenes del libro.
//
// El nodo es de bloque y guarda una ruta relativa a `assets/`. La vista previa
// en el editor se resuelve con el comando `read_asset` (data URL); la versión
// final la compone Typst al exportar.

import { Node, mergeAttributes } from '@tiptap/core';
import { ReactNodeViewRenderer } from '@tiptap/react';
import { SignaturaImageView } from '../components/SignaturaImageView';
import type { SignaturaImageOptions } from './images';

export const SignaturaImage = Node.create<SignaturaImageOptions>({
  name: 'image',
  group: 'block',
  draggable: true,

  addOptions() {
    return {
      onEdit: () => undefined,
      HTMLAttributes: {},
    };
  },

  addAttributes() {
    return {
      src: { default: null },
      alt: { default: '' },
      caption: { default: '' },
      align: { default: 'center' },
      width: { default: 100 },
    };
  },

  parseHTML() {
    return [{ tag: 'img[src]' }];
  },

  renderHTML({ HTMLAttributes }) {
    return [
      'img',
      mergeAttributes(this.options.HTMLAttributes, HTMLAttributes),
    ];
  },

  addNodeView() {
    return ReactNodeViewRenderer(SignaturaImageView);
  },
});
