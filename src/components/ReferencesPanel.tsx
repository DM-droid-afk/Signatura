import { useCallback, useEffect, useRef, useState } from 'react';
import { ArrowLeft, Download, Plus, Search, Trash2, Upload, X } from 'lucide-react';
import { open, save } from '@tauri-apps/plugin-dialog';
import { api, errorMessage } from '../api';
import {
  REFERENCE_KINDS,
  REFERENCE_KIND_LABEL,
  referenceTitle,
  type Reference,
  type ReferenceAuthor,
  type ReferenceKind,
} from '../types';
import { useToast } from './Toasts';

interface ReferencesPanelProps {
  references: Reference[];
  /** Recibe la biblioteca completa tras cada cambio persistido. */
  onChanged: (references: Reference[]) => void;
}

// ---------------------------------------------------------------------------
// Autores: edición como texto «Apellido, Nombre and …» (estilo BibTeX)
// ---------------------------------------------------------------------------

function splitAuthors(raw: string): string[] {
  const parts: string[] = [];
  let current = '';
  for (const token of raw.split(/\s+/)) {
    if (token.toLowerCase() === 'and' && current.trim()) {
      parts.push(current.trim());
      current = '';
    } else {
      current += (current ? ' ' : '') + token;
    }
  }
  if (current.trim()) parts.push(current.trim());
  return parts;
}

function parseAuthor(part: string): ReferenceAuthor | null {
  const trimmed = part.trim().replace(/^[{]+/, '').replace(/[}]+$/, '').trim();
  if (!trimmed) return null;
  const comma = trimmed.indexOf(',');
  if (comma >= 0) {
    return {
      family: trimmed.slice(0, comma).trim(),
      given: trimmed.slice(comma + 1).trim(),
    };
  }
  const tokens = trimmed.split(/\s+/);
  if (tokens.length === 1) return { family: tokens[0], given: '' };
  return {
    family: tokens[tokens.length - 1],
    given: tokens.slice(0, -1).join(' '),
  };
}

function parseAuthors(raw: string): ReferenceAuthor[] {
  return splitAuthors(raw)
    .map(parseAuthor)
    .filter((author): author is ReferenceAuthor => author !== null);
}

function authorsToText(authors: ReferenceAuthor[]): string {
  return authors
    .map((author) => (author.given ? `${author.family}, ${author.given}` : author.family))
    .join(' and ');
}

function newId(): string {
  if (typeof crypto !== 'undefined' && 'randomUUID' in crypto) {
    return crypto.randomUUID();
  }
  return `id-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
}

function emptyReference(): Reference {
  return {
    id: newId(),
    kind: 'book',
    cite_key: '',
    title: '',
    authors: [],
    year: '',
    journal: '',
    publisher: '',
    volume: '',
    issue: '',
    pages: '',
    edition: '',
    url: '',
    accessed: '',
    institution: '',
    doi: '',
    note: '',
  };
}

function cloneReference(reference: Reference): Reference {
  return { ...reference, authors: reference.authors.map((author) => ({ ...author })) };
}

/** Panel de gestión de la biblioteca de referencias del inspector. */
export function ReferencesPanel({ references, onChanged }: ReferencesPanelProps) {
  const toast = useToast();
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [draft, setDraft] = useState<Reference | null>(null);
  const [authorsText, setAuthorsText] = useState('');
  const [query, setQuery] = useState('');

  const timerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const draftRef = useRef<Reference | null>(null);
  draftRef.current = draft;

  const persist = useCallback(
    (reference: Reference) => {
      api
        .saveReference(reference)
        .then(onChanged)
        .catch((error) => toast.push('error', `No se pudo guardar la fuente: ${errorMessage(error)}`));
    },
    [onChanged, toast],
  );

  const scheduleSave = useCallback(
    (reference: Reference) => {
      if (timerRef.current) clearTimeout(timerRef.current);
      timerRef.current = setTimeout(() => {
        timerRef.current = null;
        persist(reference);
      }, 450);
    },
    [persist],
  );

  const flushPending = useCallback(() => {
    if (timerRef.current !== null) {
      clearTimeout(timerRef.current);
      timerRef.current = null;
      if (draftRef.current) persist(draftRef.current);
    }
  }, [persist]);

  useEffect(() => {
    return () => {
      if (timerRef.current) clearTimeout(timerRef.current);
    };
  }, []);

  const selectReference = (id: string) => {
    flushPending();
    const reference = references.find((item) => item.id === id);
    setSelectedId(id);
    setDraft(reference ? cloneReference(reference) : null);
    setAuthorsText(reference ? authorsToText(reference.authors) : '');
  };

  const closeEditor = () => {
    flushPending();
    setSelectedId(null);
    setDraft(null);
    setAuthorsText('');
  };

  const createReference = () => {
    flushPending();
    const reference = emptyReference();
    setSelectedId(reference.id);
    setDraft(reference);
    setAuthorsText('');
  };

  const deleteReference = () => {
    if (!draft) return;
    if (!window.confirm(`¿Eliminar la fuente «${referenceTitle(draft)}»?`)) return;
    if (timerRef.current) {
      clearTimeout(timerRef.current);
      timerRef.current = null;
    }
    const id = draft.id;
    api
      .deleteReference(id)
      .then((next) => {
        onChanged(next);
        setSelectedId(null);
        setDraft(null);
        setAuthorsText('');
      })
      .catch((error) => toast.push('error', `No se pudo eliminar la fuente: ${errorMessage(error)}`));
  };

  const updateDraft = (changes: Partial<Reference>) => {
    if (!draft) return;
    const next = { ...draft, ...changes };
    setDraft(next);
    scheduleSave(next);
  };

  const importBib = async () => {
    try {
      const selected = await open({
        title: 'Importar biblioteca BibTeX',
        multiple: false,
        directory: false,
        filters: [{ name: 'BibTeX', extensions: ['bib'] }],
      });
      if (typeof selected !== 'string') return;
      const next = await api.importBibtexPath(selected);
      onChanged(next);
      toast.push('success', `Importadas ${next.length} fuentes`);
    } catch (error) {
      toast.push('error', `No se pudo importar: ${errorMessage(error)}`);
    }
  };

  const exportBib = async () => {
    if (references.length === 0) {
      toast.push('info', 'La biblioteca está vacía.');
      return;
    }
    try {
      const path = await save({
        title: 'Exportar biblioteca BibTeX',
        defaultPath: 'referencias.bib',
        filters: [{ name: 'BibTeX', extensions: ['bib'] }],
      });
      if (!path) return;
      const saved = await api.saveBibtex(path);
      toast.push('success', `Bibliografía exportada · ${saved}`);
    } catch (error) {
      toast.push('error', `No se pudo exportar: ${errorMessage(error)}`);
    }
  };

  const folded = query.trim().toLowerCase();
  const filtered = folded
    ? references.filter((reference) =>
        [reference.title, reference.cite_key, authorsToText(reference.authors), reference.year]
          .join(' ')
          .toLowerCase()
          .includes(folded),
      )
    : references;

  // ------------------------------------------------------------------
  // Vista de edición
  // ------------------------------------------------------------------
  if (draft) {
    return (
      <div className="references-panel is-editing">
        <div className="references-editor-head">
          <button type="button" className="icon-btn" title="Volver a la lista" aria-label="Volver a la lista" onClick={closeEditor}>
            <ArrowLeft size={15} />
          </button>
          <select
            className="tool-select"
            aria-label="Tipo de fuente"
            value={draft.kind}
            onChange={(event) => updateDraft({ kind: event.target.value as ReferenceKind })}
          >
            {REFERENCE_KINDS.map((kind) => (
              <option key={kind} value={kind}>
                {REFERENCE_KIND_LABEL[kind]}
              </option>
            ))}
          </select>
          <span className="references-editor-actions">
            <button type="button" className="icon-btn" title="Eliminar fuente" aria-label="Eliminar fuente" onClick={deleteReference}>
              <Trash2 size={14} />
            </button>
            <button type="button" className="icon-btn" title="Cerrar" aria-label="Cerrar editor de fuente" onClick={closeEditor}>
              <X size={14} />
            </button>
          </span>
        </div>

        <label className="references-field">
          <span>Clave de cita</span>
          <input
            value={draft.cite_key}
            placeholder="garcia2024"
            maxLength={80}
            onChange={(event) => updateDraft({ cite_key: event.target.value.trim().toLowerCase() })}
          />
        </label>
        <label className="references-field">
          <span>Título</span>
          <input value={draft.title} placeholder="Título de la obra…" maxLength={400} onChange={(event) => updateDraft({ title: event.target.value })} />
        </label>
        <div className="references-field-row">
          <label className="references-field">
            <span>Año</span>
            <input value={draft.year} placeholder="2024" maxLength={20} onChange={(event) => updateDraft({ year: event.target.value })} />
          </label>
          <label className="references-field">
            <span>Edición</span>
            <input value={draft.edition} placeholder="2ª" maxLength={40} onChange={(event) => updateDraft({ edition: event.target.value })} />
          </label>
        </div>
        <label className="references-field">
          <span>Autores</span>
          <input
            value={authorsText}
            placeholder="Apellido, Nombre and Apellido, Nombre"
            onChange={(event) => {
              setAuthorsText(event.target.value);
              updateDraft({ authors: parseAuthors(event.target.value) });
            }}
          />
        </label>
        <label className="references-field">
          <span>Revista o contenedor</span>
          <input value={draft.journal} placeholder="Revista, serie o libro…" maxLength={300} onChange={(event) => updateDraft({ journal: event.target.value })} />
        </label>
        <div className="references-field-row">
          <label className="references-field">
            <span>Volumen</span>
            <input value={draft.volume} maxLength={40} onChange={(event) => updateDraft({ volume: event.target.value })} />
          </label>
          <label className="references-field">
            <span>Número</span>
            <input value={draft.issue} maxLength={40} onChange={(event) => updateDraft({ issue: event.target.value })} />
          </label>
          <label className="references-field">
            <span>Páginas</span>
            <input value={draft.pages} placeholder="34--56" maxLength={60} onChange={(event) => updateDraft({ pages: event.target.value })} />
          </label>
        </div>
        <label className="references-field">
          <span>Editorial o institución</span>
          <input value={draft.publisher || draft.institution} placeholder="Editorial, universidad…" maxLength={300} onChange={(event) => updateDraft(draft.kind === 'thesis' || draft.kind === 'report' ? { institution: event.target.value } : { publisher: event.target.value })} />
        </label>
        <label className="references-field">
          <span>URL</span>
          <input value={draft.url} placeholder="https://…" maxLength={500} onChange={(event) => updateDraft({ url: event.target.value })} />
        </label>
        <label className="references-field">
          <span>DOI</span>
          <input value={draft.doi} placeholder="10.…" maxLength={200} onChange={(event) => updateDraft({ doi: event.target.value })} />
        </label>
        <label className="references-field">
          <span>Nota</span>
          <textarea rows={2} value={draft.note} maxLength={1000} onChange={(event) => updateDraft({ note: event.target.value })} />
        </label>
      </div>
    );
  }

  // ------------------------------------------------------------------
  // Vista de lista
  // ------------------------------------------------------------------
  return (
    <div className="references-panel">
      <div className="references-toolbar">
        <button type="button" className="icon-btn" title="Importar .bib" aria-label="Importar BibTeX" onClick={() => void importBib()}>
          <Download size={15} />
        </button>
        <button type="button" className="icon-btn" title="Exportar .bib" aria-label="Exportar BibTeX" onClick={() => void exportBib()}>
          <Upload size={15} />
        </button>
        <button type="button" className="icon-btn" title="Nueva fuente" aria-label="Nueva fuente" onClick={createReference}>
          <Plus size={15} />
        </button>
        <span className="references-count">{references.length}</span>
      </div>

      <div className="references-search">
        <Search size={13} aria-hidden />
        <input
          type="search"
          value={query}
          placeholder="Buscar fuentes…"
          aria-label="Buscar en la biblioteca"
          onChange={(event) => setQuery(event.target.value)}
        />
      </div>

      <div className="references-list">
        {filtered.length === 0 ? (
          <p className="references-empty">
            {references.length === 0
              ? 'Importa un .bib o crea tu primera fuente para poder citar.'
              : 'Ninguna fuente coincide con la búsqueda.'}
          </p>
        ) : (
          filtered.map((reference) => (
            <button
              key={reference.id}
              type="button"
              className={`reference-item ${selectedId === reference.id ? 'is-selected' : ''}`}
              onClick={() => selectReference(reference.id)}
            >
              <span className="reference-item-main">
                <span className="reference-item-title">{referenceTitle(reference)}</span>
                <span className="reference-item-meta">
                  {REFERENCE_KIND_LABEL[reference.kind]}
                  {reference.year ? ` · ${reference.year}` : ''}
                  {reference.cite_key ? ` · @${reference.cite_key}` : ''}
                </span>
              </span>
            </button>
          ))
        )}
      </div>
    </div>
  );
}
