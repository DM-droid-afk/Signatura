import { useEffect, useMemo, useState, type FormEvent } from 'react';
import { open } from '@tauri-apps/plugin-dialog';
import { Check, FolderOpen, LoaderCircle } from 'lucide-react';
import { api, errorMessage } from '../api';
import { slugify } from '../lib/slug';
import { LANGUAGES } from '../lib/tree';
import type { ProjectPayload, TemplateInfo } from '../types';
import { Modal } from './Modal';

interface NewProjectModalProps {
  templates: TemplateInfo[];
  initialParentDir: string;
  onClose: () => void;
  onCreated: (payload: ProjectPayload) => void;
}

export function NewProjectModal({
  templates,
  initialParentDir,
  onClose,
  onCreated,
}: NewProjectModalProps) {
  const [title, setTitle] = useState('');
  const [subtitle, setSubtitle] = useState('');
  const [author, setAuthor] = useState('');
  const [publisher, setPublisher] = useState('');
  const [language, setLanguage] = useState('es');
  const [parentDir, setParentDir] = useState(initialParentDir);
  const [templateId, setTemplateId] = useState('novela_clasica');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  // Si la carpeta por defecto llega de forma asíncrona, rellénala si el
  // usuario aún no ha escrito nada.
  useEffect(() => {
    if (initialParentDir && !parentDir) setParentDir(initialParentDir);
  }, [initialParentDir, parentDir]);

  const folderName = useMemo(() => slugify(title.trim() || 'libro'), [title]);
  const selectedTemplate = templates.find((template) => template.id === templateId) ?? templates[0];

  const pickFolder = async () => {
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: 'Elige dónde guardar el libro',
        defaultPath: parentDir || undefined,
      });
      if (typeof selected === 'string') setParentDir(selected);
    } catch (err) {
      setError(errorMessage(err));
    }
  };

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (busy) return;
    if (!title.trim()) {
      setError('Escribe un título para el libro.');
      return;
    }
    if (!parentDir.trim()) {
      setError('Elige una carpeta donde guardar el libro.');
      return;
    }
    setBusy(true);
    setError('');
    try {
      const payload = await api.createProject({
        parentDir: parentDir.trim(),
        title: title.trim(),
        subtitle: subtitle.trim(),
        author: author.trim(),
        publisher: publisher.trim(),
        language,
        templateId,
      });
      onCreated(payload);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal
      title="Nuevo libro"
      subtitle="Elige una plantilla editorial; podrás ajustar cada detalle después."
      onClose={onClose}
      busy={busy}
      width={780}
      footer={
        <>
          <span className="modal-foot-note">
            {selectedTemplate ? (
              <>
                <strong>{selectedTemplate.name}</strong> · {selectedTemplate.page_size_label}
              </>
            ) : null}
          </span>
          <div className="modal-foot-actions">
            <button type="button" className="btn btn-ghost" onClick={onClose} disabled={busy}>
              Cancelar
            </button>
            <button type="submit" form="new-project-form" className="btn btn-primary" disabled={busy}>
              {busy && <LoaderCircle size={15} className="spin" />}
              {busy ? 'Preparando…' : 'Crear libro'}
            </button>
          </div>
        </>
      }
    >
      <form id="new-project-form" className="form-stack" onSubmit={submit}>
        <div className="field-group">
          <span className="field-label">Plantilla</span>
          <div className="template-grid" role="radiogroup" aria-label="Plantilla editorial">
            {templates.map((template) => {
              const active = template.id === templateId;
              return (
                <button
                  key={template.id}
                  type="button"
                  role="radio"
                  aria-checked={active}
                  className={`template-card ${active ? 'is-active' : ''}`}
                  onClick={() => setTemplateId(template.id)}
                >
                  <span
                    className="template-preview"
                    style={{ background: template.swatch_paper, color: template.swatch_ink }}
                  >
                    <span
                      className="template-preview-kicker"
                      style={{ color: template.swatch_accent }}
                    >
                      {template.id === 'tecnico' ? 'CAP. 01' : template.id === 'academico' ? '1. INTRO' : 'CAPÍTULO'}
                    </span>
                    <span
                      className="template-preview-title"
                      style={{
                        fontFamily: template.serif
                          ? "var(--font-display)"
                          : "var(--font-sans)",
                      }}
                    >
                      {template.id === 'novela_clasica' ? 'La primera página' : 'Título de muestra'}
                    </span>
                    <span className="template-preview-rule" style={{ background: template.swatch_accent }} />
                    <span className="template-preview-lines" aria-hidden>
                      <i />
                      <i />
                      <i />
                      <i style={{ width: '62%' }} />
                    </span>
                    {active && (
                      <span className="template-preview-check" aria-hidden>
                        <Check size={12} strokeWidth={3} />
                      </span>
                    )}
                  </span>
                  <span className="template-card-name">{template.name}</span>
                  <span className="template-card-tag">{template.tagline}</span>
                </button>
              );
            })}
          </div>
          {selectedTemplate && (
            <p className="template-description">{selectedTemplate.description}</p>
          )}
        </div>

        <div className="form-grid two">
          <label className="field">
            <span className="field-label">Título</span>
            <input
              data-autofocus
              type="text"
              value={title}
              onChange={(event) => setTitle(event.target.value)}
              placeholder="El nombre de tu libro"
              autoComplete="off"
              spellCheck={false}
              maxLength={200}
            />
          </label>
          <label className="field">
            <span className="field-label">Autor</span>
            <input
              type="text"
              value={author}
              onChange={(event) => setAuthor(event.target.value)}
              placeholder="Tu nombre"
              autoComplete="off"
              maxLength={160}
            />
          </label>
        </div>

        <div className="form-grid two">
          <label className="field">
            <span className="field-label">Subtítulo <em>opcional</em></span>
            <input
              type="text"
              value={subtitle}
              onChange={(event) => setSubtitle(event.target.value)}
              placeholder="Una línea que acompañe al título"
              autoComplete="off"
              maxLength={200}
            />
          </label>
          <label className="field">
            <span className="field-label">Editorial o sello <em>opcional</em></span>
            <input
              type="text"
              value={publisher}
              onChange={(event) => setPublisher(event.target.value)}
              placeholder="Aparece en la portada y los créditos"
              autoComplete="off"
              maxLength={160}
            />
          </label>
        </div>

        <div className="form-grid two">
          <label className="field">
            <span className="field-label">Idioma</span>
            <select value={language} onChange={(event) => setLanguage(event.target.value)}>
              {LANGUAGES.map((lang) => (
                <option key={lang.code} value={lang.code}>
                  {lang.label}
                </option>
              ))}
            </select>
          </label>
          <div className="field">
            <span className="field-label">Carpeta del libro</span>
            <div className="folder-preview" title={parentDir ? `${parentDir}\\${folderName}` : folderName}>
              <span className="folder-preview-name">{folderName}</span>
              <span className="folder-preview-path">{parentDir || 'Sin ubicación'}</span>
            </div>
          </div>
        </div>

        <div className="field">
          <span className="field-label">Ubicación</span>
          <div className="input-with-button">
            <input
              type="text"
              value={parentDir}
              onChange={(event) => setParentDir(event.target.value)}
              placeholder="Carpeta donde se creará el proyecto"
              spellCheck={false}
            />
            <button type="button" className="btn btn-secondary" onClick={pickFolder}>
              <FolderOpen size={15} /> Elegir…
            </button>
          </div>
          <p className="field-hint">
            Se creará la carpeta <code>{folderName}</code> con todo lo necesario dentro.
          </p>
        </div>

        {error && (
          <div className="form-error" role="alert">
            {error}
          </div>
        )}
      </form>
    </Modal>
  );
}
