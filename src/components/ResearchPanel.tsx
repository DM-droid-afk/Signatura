import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react';
import {
  ArrowLeft,
  CalendarDays,
  MapPin,
  Plus,
  StickyNote,
  Trash2,
  Users,
  X,
} from 'lucide-react';
import { api, errorMessage } from '../api';
import {
  RESEARCH_KINDS,
  RESEARCH_KIND_LABEL,
  researchTitle,
  type ResearchCard,
  type ResearchEvent,
  type ResearchKind,
} from '../types';
import { useToast } from './Toasts';

interface ResearchPanelProps {
  research: ResearchCard[];
  /** Recibe la lista completa tras cada cambio persisted. */
  onChanged: (cards: ResearchCard[]) => void;
  /** Id de ficha que la barra lateral pidió abrir (búsqueda global). */
  focusId: string | null;
  onFocusConsumed: () => void;
}

const KIND_ICON: Record<ResearchKind, ReactNode> = {
  character: <Users size={13} />,
  location: <MapPin size={13} />,
  timeline: <CalendarDays size={13} />,
  note: <StickyNote size={13} />,
};

function newId(): string {
  if (typeof crypto !== 'undefined' && 'randomUUID' in crypto) {
    return crypto.randomUUID();
  }
  return `id-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
}

function cloneCard(card: ResearchCard): ResearchCard {
  return {
    ...card,
    tags: [...card.tags],
    links: [...card.links],
    events: card.events.map((event) => ({ ...event })),
  };
}

/** Panel de investigación del inspector: fichas, líneas de tiempo y notas. */
export function ResearchPanel({ research, onChanged, focusId, onFocusConsumed }: ResearchPanelProps) {
  const toast = useToast();
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [draft, setDraft] = useState<ResearchCard | null>(null);
  const [filter, setFilter] = useState<ResearchKind | 'all'>('all');
  const [newKind, setNewKind] = useState<ResearchKind>('character');
  const [newTitle, setNewTitle] = useState('');
  const [tagInput, setTagInput] = useState('');

  const timerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const draftRef = useRef<ResearchCard | null>(null);
  draftRef.current = draft;

  const persist = useCallback(
    (card: ResearchCard) => {
      api
        .saveResearchCard(card)
        .then(onChanged)
        .catch((error) => toast.push('error', `No se pudo guardar la ficha: ${errorMessage(error)}`));
    },
    [onChanged, toast],
  );

  const scheduleSave = useCallback(
    (card: ResearchCard) => {
      if (timerRef.current) clearTimeout(timerRef.current);
      timerRef.current = setTimeout(() => {
        timerRef.current = null;
        persist(card);
      }, 450);
    },
    [persist],
  );

  /** Guarda de inmediato una edición pendiente al cambiar de ficha o salir. */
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

  const selectCard = useCallback(
    (id: string) => {
      flushPending();
      const card = research.find((item) => item.id === id);
      setSelectedId(id);
      setDraft(card ? cloneCard(card) : null);
      setTagInput('');
    },
    [flushPending, research],
  );

  // La búsqueda global puede pedir abrir una ficha concreta.
  useEffect(() => {
    if (!focusId) return;
    selectCard(focusId);
    onFocusConsumed();
    // Sólo reaccionamos al cambio de focusId; selectCard lee research actual.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [focusId]);

  const updateDraft = (changes: Partial<ResearchCard>) => {
    if (!draft) return;
    const next = { ...draft, ...changes };
    setDraft(next);
    scheduleSave(next);
  };

  const closeEditor = () => {
    flushPending();
    setSelectedId(null);
    setDraft(null);
    setTagInput('');
  };

  const createCard = async () => {
    try {
      const card = await api.createResearchCard(newKind, newTitle.trim());
      onChanged([...research, card]);
      setNewTitle('');
      setSelectedId(card.id);
      setDraft(cloneCard(card));
      setTagInput('');
    } catch (error) {
      toast.push('error', `No se pudo crear la ficha: ${errorMessage(error)}`);
    }
  };

  const deleteCard = () => {
    if (!draft) return;
    if (!window.confirm(`¿Eliminar la ficha «${researchTitle(draft)}»?`)) return;
    if (timerRef.current) {
      clearTimeout(timerRef.current);
      timerRef.current = null;
    }
    const id = draft.id;
    api
      .deleteResearchCard(id)
      .then((cards) => {
        onChanged(cards);
        setSelectedId(null);
        setDraft(null);
        setTagInput('');
      })
      .catch((error) => toast.push('error', `No se pudo eliminar la ficha: ${errorMessage(error)}`));
  };

  // --- Etiquetas -----------------------------------------------------------
  const addTag = () => {
    const value = tagInput.trim().toLowerCase();
    setTagInput('');
    if (!value || !draft || draft.tags.includes(value)) return;
    updateDraft({ tags: [...draft.tags, value] });
  };

  const removeTag = (tag: string) => {
    if (!draft) return;
    updateDraft({ tags: draft.tags.filter((item) => item !== tag) });
  };

  // --- Sucesos de la línea de tiempo --------------------------------------
  const addEvent = () => {
    if (!draft) return;
    const event: ResearchEvent = { id: newId(), when: '', title: '', description: '' };
    updateDraft({ events: [...draft.events, event] });
  };

  const updateEvent = (id: string, changes: Partial<ResearchEvent>) => {
    if (!draft) return;
    updateDraft({
      events: draft.events.map((event) => (event.id === id ? { ...event, ...changes } : event)),
    });
  };

  const removeEvent = (id: string) => {
    if (!draft) return;
    updateDraft({ events: draft.events.filter((event) => event.id !== id) });
  };

  const filtered =
    filter === 'all' ? research : research.filter((card) => card.kind === filter);

  // --- Vista de edición ----------------------------------------------------
  if (draft) {
    return (
      <div className="research-panel is-editing">
        <div className="research-editor-head">
          <button type="button" className="icon-btn" title="Volver a la lista" aria-label="Volver a la lista" onClick={closeEditor}>
            <ArrowLeft size={15} />
          </button>
          <select
            className="tool-select"
            aria-label="Tipo de ficha"
            value={draft.kind}
            onChange={(event) => updateDraft({ kind: event.target.value as ResearchKind })}
          >
            {RESEARCH_KINDS.map((kind) => (
              <option key={kind} value={kind}>
                {RESEARCH_KIND_LABEL[kind]}
              </option>
            ))}
          </select>
          <span className="research-editor-actions">
            <button type="button" className="icon-btn" title="Eliminar ficha" aria-label="Eliminar ficha" onClick={deleteCard}>
              <Trash2 size={14} />
            </button>
            <button type="button" className="icon-btn" title="Cerrar" aria-label="Cerrar editor de ficha" onClick={closeEditor}>
              <X size={14} />
            </button>
          </span>
        </div>

        <input
          className="research-title-input"
          value={draft.title}
          placeholder={`Título de la ${RESEARCH_KIND_LABEL[draft.kind].toLowerCase()}…`}
          maxLength={200}
          onChange={(event) => updateDraft({ title: event.target.value })}
        />

        <textarea
          className="research-body-input"
          value={draft.body}
          placeholder="Apuntes, trasfondo, descripciones…"
          rows={7}
          onChange={(event) => updateDraft({ body: event.target.value })}
        />

        <div className="research-tags">
          {draft.tags.map((tag) => (
            <span key={tag} className="research-tag">
              {tag}
              <button type="button" aria-label={`Quitar etiqueta ${tag}`} onClick={() => removeTag(tag)}>
                <X size={10} />
              </button>
            </span>
          ))}
          <input
            className="research-tag-input"
            value={tagInput}
            placeholder="Etiqueta…"
            maxLength={40}
            onChange={(event) => setTagInput(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === 'Enter' || event.key === ',') {
                event.preventDefault();
                addTag();
              }
            }}
          />
        </div>

        {draft.kind === 'timeline' && (
          <div className="research-events">
            <div className="research-events-head">
              <span>Sucesos</span>
              <button type="button" className="text-action" onClick={addEvent}>
                <Plus size={12} /> Añadir
              </button>
            </div>
            {draft.events.length === 0 ? (
              <p className="research-events-empty">Sin sucesos todavía.</p>
            ) : (
              draft.events.map((event) => (
                <div key={event.id} className="research-event">
                  <input
                    className="research-event-when"
                    value={event.when}
                    placeholder="Cuándo"
                    onChange={(e) => updateEvent(event.id, { when: e.target.value })}
                  />
                  <input
                    value={event.title}
                    placeholder="Suceso"
                    onChange={(e) => updateEvent(event.id, { title: e.target.value })}
                  />
                  <button type="button" className="icon-btn" aria-label="Quitar suceso" onClick={() => removeEvent(event.id)}>
                    <X size={12} />
                  </button>
                </div>
              ))
            )}
          </div>
        )}
      </div>
    );
  }

  // --- Vista de lista ------------------------------------------------------
  return (
    <div className="research-panel">
      <div className="research-new">
        <select
          className="tool-select"
          aria-label="Tipo de ficha nueva"
          value={newKind}
          onChange={(event) => setNewKind(event.target.value as ResearchKind)}
        >
          {RESEARCH_KINDS.map((kind) => (
            <option key={kind} value={kind}>
              {RESEARCH_KIND_LABEL[kind]}
            </option>
          ))}
        </select>
        <input
          value={newTitle}
          placeholder="Título…"
          maxLength={200}
          onChange={(event) => setNewTitle(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === 'Enter') {
              event.preventDefault();
              void createCard();
            }
          }}
        />
        <button type="button" className="icon-btn" title="Crear ficha" aria-label="Crear ficha" onClick={() => void createCard()}>
          <Plus size={15} />
        </button>
      </div>

      <div className="research-filters" role="tablist" aria-label="Filtrar fichas">
        <button
          type="button"
          className={`research-filter ${filter === 'all' ? 'is-active' : ''}`}
          aria-pressed={filter === 'all'}
          onClick={() => setFilter('all')}
        >
          Todas
        </button>
        {RESEARCH_KINDS.map((kind) => (
          <button
            key={kind}
            type="button"
            className={`research-filter ${filter === kind ? 'is-active' : ''}`}
            aria-pressed={filter === kind}
            onClick={() => setFilter(kind)}
          >
            {RESEARCH_KIND_LABEL[kind]}
          </button>
        ))}
      </div>

      <div className="research-list">
        {filtered.length === 0 ? (
          <p className="research-empty">
            {research.length === 0
              ? 'Crea tu primera ficha: personajes, lugares, líneas de tiempo o notas.'
              : 'Ninguna ficha en este filtro.'}
          </p>
        ) : (
          filtered.map((card) => (
            <button
              key={card.id}
              type="button"
              className={`research-item ${selectedId === card.id ? 'is-selected' : ''}`}
              onClick={() => selectCard(card.id)}
            >
              <span className="research-item-icon" aria-hidden>
                {KIND_ICON[card.kind]}
              </span>
              <span className="research-item-title">{researchTitle(card)}</span>
              <span className="research-item-kind">{RESEARCH_KIND_LABEL[card.kind]}</span>
            </button>
          ))
        )}
      </div>
    </div>
  );
}
