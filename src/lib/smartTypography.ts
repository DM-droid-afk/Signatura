// Tipografía inteligente al escribir.
//
// Convierte, según los ajustes: «...» en elipsis (…), «--» en raya de diálogo
// (—) y las comillas rectas en comillas latinas (« */) o inglesas (“ ”).
// Es a propósito conservador: ante cualquier posición ambigua deja que
// ProseMirror inserte el carácter tal cual.

import { Extension } from '@tiptap/core';
import { Plugin, TextSelection } from '@tiptap/pm/state';

export type SmartQuotesOption = 'none' | 'latin' | 'english';

export interface SmartTypographyState {
  quotes: SmartQuotesOption;
  ellipsis: boolean;
  dash: boolean;
}

export interface SmartTypographyOptions {
  /** Lee los ajustes vigentes en cada pulsación (permite cambiarlos en vivo). */
  getState: () => SmartTypographyState;
}

/** Caracteres que indican que la comilla siguiente debe de cierre. */
const BEFORE_CLOSING = /[0-9A-Za-z\u00C0-\u024F.,!?:;)\]}»""''…—]/;

function quoteFor(quotes: SmartQuotesOption, single: boolean, opening: boolean): string {
  if (single) return opening ? '\u2018' : '\u2019';
  if (quotes === 'latin') return opening ? '\u00AB' : '\u00BB';
  return opening ? '\u201C' : '\u201D';
}

export const SmartTypography = Extension.create<SmartTypographyOptions>({
  name: 'smartTypography',

  addOptions() {
    return { getState: () => ({ quotes: 'none', ellipsis: false, dash: false }) };
  },

  addProseMirrorPlugins() {
    const getState = this.options.getState;
    return [
      new Plugin({
        props: {
          handleTextInput(view, from, to, text) {
            if (text.length !== 1 || from !== to) return false;
            const state = getState();
            const { doc } = view.state;
            const $from = doc.resolve(from);
            const before = $from.parent.textBetween(0, $from.parentOffset, '\n', '\n');
            const prev = before.slice(-1);
            const prev2 = before.slice(-2);
            // ¿La posición cae dentro del mismo bloque de texto?
            const sameBlock = (pos: number) => pos >= 0 && doc.resolve(pos).start() === $from.start();

            if (state.ellipsis && text === '.' && prev2 === '..' && sameBlock(from - 2)) {
              const tr = view.state.tr.replaceWith(from - 2, from, view.state.schema.text('\u2026'));
              tr.setSelection(TextSelection.near(tr.doc.resolve(from - 1)));
              view.dispatch(tr.scrollIntoView());
              return true;
            }

            if (state.dash && text === '-' && prev === '-' && sameBlock(from - 1)) {
              const tr = view.state.tr.replaceWith(from - 1, from, view.state.schema.text('\u2014'));
              tr.setSelection(TextSelection.near(tr.doc.resolve(from)));
              view.dispatch(tr.scrollIntoView());
              return true;
            }

            if (state.quotes !== 'none' && (text === '"' || text === "'")) {
              const opening = !BEFORE_CLOSING.test(prev);
              const replacement = quoteFor(state.quotes, text === "'", opening);
              const tr = view.state.tr.replaceWith(from, to, view.state.schema.text(replacement));
              tr.setSelection(TextSelection.near(tr.doc.resolve(from + 1)));
              view.dispatch(tr.scrollIntoView());
              return true;
            }

            return false;
          },
        },
      }),
    ];
  },
});
