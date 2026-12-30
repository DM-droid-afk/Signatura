import { useEffect, useState } from 'react';
import { NodeViewWrapper, type NodeViewProps } from '@tiptap/react';
import { countNotesUpTo, noteKindOf, type NoteReferenceOptions } from '../lib/notes';

/** Vista interactiva de una referencia a nota dentro del editor. */
export function NoteReferenceView({ node, editor, getPos, extension, selected }: NodeViewProps) {
  const kind = noteKindOf(node);
  const id = typeof node.attrs.id === 'string' ? node.attrs.id : '';
  const body = typeof node.attrs.body === 'string' ? node.attrs.body : '';
  const [index, setIndex] = useState(1);

  // Renumera cuando se insertan o eliminan notas en cualquier punto del documento.
  useEffect(() => {
    const update = () => {
      const pos = getPos();
      if (typeof pos !== 'number') return;
      setIndex(countNotesUpTo(editor, pos, kind));
    };
    update();
    editor.on('transaction', update);
    return () => {
      editor.off('transaction', update);
    };
  }, [editor, getPos, kind]);

  const open = () => {
    const pos = getPos();
    if (typeof pos !== 'number') return;
    const options = extension.options as NoteReferenceOptions;
    options.onOpen({ id, kind, body, pos, index: countNotesUpTo(editor, pos, kind) });
  };

  const label = kind === 'footnote' ? 'Nota al pie' : 'Nota final';
  const preview = body.trim();
  const title = preview
    ? `${label} ${index}: ${preview}`
    : `${label} ${index} vacía · clic para escribir`;

  return (
    <NodeViewWrapper
      as="sup"
      className={`note-ref ${selected ? 'is-selected' : ''}`}
      data-note-kind={kind}
    >
      <button
        type="button"
        className={`note-ref-btn ${preview ? '' : 'is-empty'}`}
        title={title}
        aria-label={title}
        onMouseDown={(event) => event.preventDefault()}
        onClick={(event) => {
          event.preventDefault();
          event.stopPropagation();
          open();
        }}
      >
        {index}
      </button>
    </NodeViewWrapper>
  );
}
