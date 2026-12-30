import { useEffect, useState, type ReactNode } from 'react';
import { openUrl } from '@tauri-apps/plugin-opener';
import {
  BookOpen,
  Check,
  Database,
  Download,
  ExternalLink,
  Gauge,
  Keyboard,
  Layout,
  LoaderCircle,
  PenLine,
  RefreshCw,
  RotateCcw,
  Sparkles,
} from 'lucide-react';
import { errorMessage, isTauriRuntime } from '../api';
import { useSettings } from '../lib/SettingsContext';
import { LANGUAGE_OPTIONS, type FocusHide, type SmartQuotes, type ThemeSetting } from '../lib/settings';
import {
  APP_VERSION,
  OFFICIAL_SITE,
  checkForUpdates,
  type UpdateCheck,
} from '../lib/updates';
import { Modal } from './Modal';

const CHANGELOG: { version: string; date: string; notes: string[] }[] = [
  {
    version: '0.1.0',
    date: 'Diciembre de 2026',
    notes: [
      'Editor enriquecido con notas al pie/finales, imágenes, tablas y citas.',
      'Investigación: fichas de personajes, lugares, líneas de tiempo y notas.',
      'Bibliografía con importación/exportación BibTeX y cinco estilos de citación.',
      'Portada por capas con imagen de fondo y exportación PDF/PNG.',
      'Exportación a PDF, Markdown, HTML, EPUB 3 y DOCX.',
      'Ajustes de editor, interfaz, animaciones, guardado y estadísticas.',
    ],
  },
];

const SHORTCUTS: { keys: string; action: string }[] = [
  { keys: 'Ctrl + B', action: 'Negrita' },
  { keys: 'Ctrl + I', action: 'Cursiva' },
  { keys: 'Ctrl + K', action: 'Insertar o editar enlace' },
  { keys: 'Ctrl + F', action: 'Buscar y reemplazar' },
  { keys: 'Ctrl + Z', action: 'Deshacer' },
  { keys: 'Ctrl + Y', action: 'Rehacer' },
  { keys: 'Esc', action: 'Salir del modo enfoque / cerrar diálogos' },
];

function Toggle({
  checked,
  onChange,
  label,
}: {
  checked: boolean;
  onChange: (value: boolean) => void;
  label: string;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      className={`setting-toggle ${checked ? 'is-on' : ''}`}
      onClick={() => onChange(!checked)}
    >
      <span className="setting-toggle-knob" />
    </button>
  );
}

function Row({
  title,
  hint,
  control,
}: {
  title: string;
  hint?: string;
  control: ReactNode;
}) {
  return (
    <div className="setting-row">
      <div className="setting-row-text">
        <span className="setting-row-title">{title}</span>
        {hint && <span className="setting-row-hint">{hint}</span>}
      </div>
      <div className="setting-row-control">{control}</div>
    </div>
  );
}

function Section({
  icon,
  title,
  children,
}: {
  icon: ReactNode;
  title: string;
  children: ReactNode;
}) {
  return (
    <section className="settings-section">
      <div className="settings-section-title">
        <span className="settings-section-icon" aria-hidden>
          {icon}
        </span>
        {title}
      </div>
      {children}
    </section>
  );
}

interface SettingsModalProps {
  onClose: () => void;
  /** Vuelve a lanzar el recorrido guiado (sólo desde un libro abierto). */
  onReplayTour?: () => void;
}

/** Modal de ajustes de Signatura, agrupado por categorías. */
export function SettingsModal({ onClose, onReplayTour }: SettingsModalProps) {
  const { settings, update, reset } = useSettings();
  const [tab, setTab] = useState<'editor' | 'interfaz' | 'archivos' | 'datos' | 'general'>('editor');

  // Comprobación de actualizaciones contra la última release del repositorio.
  const [updateStatus, setUpdateStatus] = useState<'idle' | 'loading' | 'done' | 'error'>('idle');
  const [updateInfo, setUpdateInfo] = useState<UpdateCheck | null>(null);
  const [updateError, setUpdateError] = useState('');
  const [openError, setOpenError] = useState('');

  const runUpdateCheck = async () => {
    setUpdateStatus('loading');
    setUpdateError('');
    try {
      const result = await checkForUpdates(APP_VERSION);
      setUpdateInfo(result);
      setUpdateStatus('done');
    } catch (reason) {
      setUpdateInfo(null);
      setUpdateError(errorMessage(reason));
      setUpdateStatus('error');
    }
  };

  // Se consulta al entrar en la pestaña General (y se puede repetir a mano).
  useEffect(() => {
    if (tab !== 'general' || updateStatus !== 'idle') return;
    void runUpdateCheck();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tab, updateStatus]);

  const openOfficialSite = async () => {
    setOpenError('');
    try {
      if (isTauriRuntime()) {
        await openUrl(OFFICIAL_SITE);
      } else {
        window.open(OFFICIAL_SITE, '_blank', 'noopener,noreferrer');
      }
    } catch (reason) {
      setOpenError(`No se pudo abrir el navegador: ${errorMessage(reason)}`);
    }
  };

  const formatReleaseDate = (iso: string): string => {
    if (!iso) return '';
    const date = new Date(iso);
    if (Number.isNaN(date.getTime())) return '';
    return date.toLocaleDateString('es', { day: 'numeric', month: 'long', year: 'numeric' });
  };

  return (
    <Modal
      title="Ajustes"
      subtitle="Las preferencias se guardan en este equipo y se aplican al instante."
      onClose={onClose}
      width={720}
    >
      <div className="settings-layout">
        <nav className="settings-nav" aria-label="Categorías de ajustes">
          {(
            [
              ['editor', 'Editor y escritura', <PenLine size={15} key="e" />],
              ['interfaz', 'Interfaz y animaciones', <Layout size={15} key="i" />],
              ['archivos', 'Guardado y respaldos', <Database size={15} key="a" />],
              ['datos', 'Metas y estadísticas', <Gauge size={15} key="d" />],
              ['general', 'General y actualizaciones', <Sparkles size={15} key="g" />],
            ] as const
          ).map(([id, label, icon]) => (
            <button
              key={id}
              type="button"
              className={`settings-nav-item ${tab === id ? 'is-active' : ''}`}
              onClick={() => setTab(id)}
            >
              {icon}
              {label}
            </button>
          ))}
        </nav>

        <div className="settings-content">
          {tab === 'editor' && (
            <Section icon={<PenLine size={15} />} title="Editor y escritura">
              <Row
                title="Atenuar párrafos inactivos"
                hint="Cuánto se apaga el texto que no estás editando al resaltar el párrafo activo."
                control={
                  <div className="setting-slider">
                    <input
                      type="range"
                      min={10}
                      max={100}
                      step={5}
                      value={Math.round(settings.dimOpacity * 100)}
                      onChange={(event) => update('dimOpacity', Number(event.target.value) / 100)}
                    />
                    <span className="setting-slider-value">{Math.round(settings.dimOpacity * 100)}%</span>
                  </div>
                }
              />
              <Row
                title="Altura del cursor (máquina de escribir)"
                hint="Posición vertical del cursor cuando el modo typewriter mantiene el cursor centrado."
                control={
                  <div className="setting-slider">
                    <input
                      type="range"
                      min={20}
                      max={60}
                      step={2}
                      value={Math.round(settings.typewriterOffset * 100)}
                      onChange={(event) => update('typewriterOffset', Number(event.target.value) / 100)}
                    />
                    <span className="setting-slider-value">{Math.round(settings.typewriterOffset * 100)}%</span>
                  </div>
                }
              />
              <Row
                title="Corrector ortográfico"
                control={
                  <Toggle
                    checked={settings.spellcheck}
                    onChange={(value) => update('spellcheck', value)}
                    label="Corrector ortográfico"
                  />
                }
              />
              <Row
                title="Idioma del corrector"
                control={
                  <select
                    value={settings.spellcheckLanguage}
                    onChange={(event) => update('spellcheckLanguage', event.target.value)}
                  >
                    {LANGUAGE_OPTIONS.map((language) => (
                      <option key={language.code} value={language.code}>
                        {language.label}
                      </option>
                    ))}
                  </select>
                }
              />
              <Row
                title="Comillas inteligentes"
                hint="Convierte las comillas rectas al estilo elegido al escribir."
                control={
                  <select
                    value={settings.smartQuotes}
                    onChange={(event) => update('smartQuotes', event.target.value as SmartQuotes)}
                  >
                    <option value="none">Desactivadas</option>
                    <option value="latin">Latinas « »</option>
                    <option value="english">Inglesas “ ”</option>
                  </select>
                }
              />
              <Row
                title="Elipsis automática"
                hint="Convierte «...» en … al escribir."
                control={
                  <Toggle
                    checked={settings.smartEllipsis}
                    onChange={(value) => update('smartEllipsis', value)}
                    label="Elipsis automática"
                  />
                }
              />
              <Row
                title="Raya de diálogo"
                hint="Convierte «--» en — al escribir, útil para novela en español."
                control={
                  <Toggle
                    checked={settings.smartDash}
                    onChange={(value) => update('smartDash', value)}
                    label="Raya de diálogo"
                  />
                }
              />
              <Row
                title="El modo enfoque oculta"
                control={
                  <select
                    value={settings.focusHide}
                    onChange={(event) => update('focusHide', event.target.value as FocusHide)}
                  >
                    <option value="panels">Los paneles laterales</option>
                    <option value="topbar">La barra superior</option>
                    <option value="both">Paneles y barra superior</option>
                    <option value="counter">Solo el contador de palabras</option>
                  </select>
                }
              />
            </Section>
          )}

          {tab === 'interfaz' && (
            <Section icon={<Layout size={15} />} title="Interfaz y animaciones">
              <Row
                title="Animaciones"
                hint="Interruptor maestro: transiciones de paneles, modales y scroll suave."
                control={
                  <Toggle
                    checked={settings.animations}
                    onChange={(value) => update('animations', value)}
                    label="Animaciones"
                  />
                }
              />
              <Row
                title="Tema"
                control={
                  <select
                    value={settings.theme}
                    onChange={(event) => update('theme', event.target.value as ThemeSetting)}
                  >
                    <option value="light">Claro</option>
                    <option value="dark">Oscuro</option>
                    <option value="amoled">Negro puro (AMOLED)</option>
                    <option value="system">Seguir al sistema</option>
                  </select>
                }
              />
              <Row
                title="Escala de la interfaz"
                hint="Agrandece o encoge menús y barras, sin tocar el tamaño de letra del libro."
                control={
                  <div className="setting-slider">
                    <input
                      type="range"
                      min={80}
                      max={130}
                      step={5}
                      value={Math.round(settings.uiScale * 100)}
                      onChange={(event) => update('uiScale', Number(event.target.value) / 100)}
                    />
                    <span className="setting-slider-value">{Math.round(settings.uiScale * 100)}%</span>
                  </div>
                }
              />
              <Row
                title="Paneles abiertos al abrir un libro"
                control={
                  <Toggle
                    checked={settings.panelsOpenByDefault}
                    onChange={(value) => update('panelsOpenByDefault', value)}
                    label="Paneles abiertos por defecto"
                  />
                }
              />
            </Section>
          )}

          {tab === 'archivos' && (
            <Section icon={<Database size={15} />} title="Guardado, respaldos y archivos">
              <Row
                title="Autoguardado"
                hint="Pausa sin teclear antes de guardar los cambios."
                control={
                  <div className="setting-slider">
                    <input
                      type="range"
                      min={200}
                      max={3000}
                      step={100}
                      value={settings.autosaveDelay}
                      onChange={(event) => update('autosaveDelay', Number(event.target.value))}
                    />
                    <span className="setting-slider-value">{(settings.autosaveDelay / 1000).toFixed(1)} s</span>
                  </div>
                }
              />
              <Row
                title="Respaldo automático al cerrar"
                hint="Crea una instantánea en .history/ cada vez que cierras un libro."
                control={
                  <Toggle
                    checked={settings.autoBackupOnClose}
                    onChange={(value) => update('autoBackupOnClose', value)}
                    label="Respaldo automático al cerrar"
                  />
                }
              />
              <Row
                title="Abrir el último libro al iniciar"
                control={
                  <Toggle
                    checked={settings.openLastBook}
                    onChange={(value) => update('openLastBook', value)}
                    label="Abrir el último libro al iniciar"
                  />
                }
              />
            </Section>
          )}

          {tab === 'datos' && (
            <Section icon={<Gauge size={15} />} title="Metas y estadísticas">
              <Row
                title="Velocidad de lectura"
                hint="Palabras por minuto usadas para estimar el tiempo de lectura."
                control={
                  <div className="setting-slider">
                    <input
                      type="range"
                      min={120}
                      max={400}
                      step={10}
                      value={settings.readingSpeed}
                      onChange={(event) => update('readingSpeed', Number(event.target.value))}
                    />
                    <span className="setting-slider-value">{settings.readingSpeed} ppm</span>
                  </div>
                }
              />
              <Row
                title="Contar preliminares y apéndices"
                hint="Incluye prefacio, dedicatoria, créditos y apéndices en el total de palabras."
                control={
                  <Toggle
                    checked={settings.countFrontMatter}
                    onChange={(value) => update('countFrontMatter', value)}
                    label="Contar preliminares"
                  />
                }
              />
            </Section>
          )}

          {tab === 'general' && (
            <>
              <Section icon={<Sparkles size={15} />} title="Actualizaciones">
                <div className="settings-about">
                  <div className="settings-update">
                    <div className="settings-version">
                      <BookOpen size={15} />
                      <span>
                        Signatura <strong>{APP_VERSION}</strong>
                      </span>
                    </div>
                    <div className="settings-update-actions">
                      <button
                        type="button"
                        className="btn btn-secondary btn-sm"
                        disabled={updateStatus === 'loading'}
                        onClick={() => void runUpdateCheck()}
                      >
                        {updateStatus === 'loading' ? (
                          <LoaderCircle size={14} className="spin" />
                        ) : (
                          <RefreshCw size={14} />
                        )}
                        {updateStatus === 'loading' ? 'Buscando…' : 'Buscar actualizaciones'}
                      </button>
                      <button
                        type="button"
                        className="btn btn-ghost btn-sm"
                        onClick={() => void openOfficialSite()}
                      >
                        <ExternalLink size={14} /> Web oficial
                      </button>
                    </div>
                  </div>

                  {updateStatus === 'done' && updateInfo?.kind === 'available' && (
                    <div className="settings-update-banner is-available">
                      <Download size={16} />
                      <div>
                        <strong>Nueva versión disponible: v{updateInfo.latestVersion}</strong>
                        <span>
                          {formatReleaseDate(updateInfo.publishedAt)
                            ? `Publicada el ${formatReleaseDate(updateInfo.publishedAt)}. `
                            : ''}
                          Descarga la actualización desde la web oficial de Signatura.
                        </span>
                      </div>
                      <button
                        type="button"
                        className="btn btn-primary btn-sm"
                        onClick={() => void openOfficialSite()}
                      >
                        <Download size={14} /> Descargar actualización
                      </button>
                    </div>
                  )}
                  {updateStatus === 'done' && updateInfo?.kind === 'latest' && (
                    <div className="settings-update-banner is-latest">
                      <Check size={16} />
                      <div>
                        <strong>Estás al día</strong>
                        <span>La última versión publicada es v{updateInfo.latestVersion}.</span>
                      </div>
                    </div>
                  )}
                  {updateStatus === 'done' && updateInfo?.kind === 'none' && (
                    <div className="settings-update-banner">
                      <Sparkles size={16} />
                      <div>
                        <strong>Todavía no hay versiones publicadas</strong>
                        <span>Cuando se publique una release aparecerá aquí el aviso.</span>
                      </div>
                    </div>
                  )}
                  {updateStatus === 'error' && (
                    <div className="settings-update-banner is-error">
                      <ExternalLink size={16} />
                      <div>
                        <strong>No se pudo comprobar si hay actualizaciones</strong>
                        <span>
                          {updateError}. Puedes visitar igualmente la web oficial para ver la
                          última versión.
                        </span>
                      </div>
                    </div>
                  )}
                  {openError && <p className="settings-update-error">{openError}</p>}

                  {CHANGELOG.map((release) => (
                    <div key={release.version} className="settings-changelog">
                      <div className="settings-changelog-head">
                        <strong>v{release.version}</strong>
                        <span>{release.date}</span>
                      </div>
                      <ul>
                        {release.notes.map((note) => (
                          <li key={note}>{note}</li>
                        ))}
                      </ul>
                    </div>
                  ))}
                </div>
              </Section>

              {onReplayTour && (
                <Section icon={<Sparkles size={15} />} title="Recorrido guiado">
                  <div className="settings-reset">
                    <p>
                      Vuelve a ver el mini tutorial que explica la estructura, el editor, el
                      panel del libro, el diseño, la exportación y los ajustes.
                    </p>
                    <button type="button" className="btn btn-secondary" onClick={onReplayTour}>
                      <Sparkles size={14} /> Ver tutorial de nuevo
                    </button>
                  </div>
                </Section>
              )}

              <Section icon={<Keyboard size={15} />} title="Atajos de teclado">
                <div className="settings-shortcuts">
                  {SHORTCUTS.map((shortcut) => (
                    <div key={shortcut.keys} className="settings-shortcut">
                      <kbd>{shortcut.keys}</kbd>
                      <span>{shortcut.action}</span>
                    </div>
                  ))}
                </div>
              </Section>

              <Section icon={<RotateCcw size={15} />} title="Restablecer">
                <div className="settings-reset">
                  <p>Devuelve todos los ajustes a sus valores por defecto.</p>
                  <button type="button" className="btn btn-secondary" onClick={reset}>
                    <RotateCcw size={14} /> Restablecer ajustes
                  </button>
                </div>
              </Section>
            </>
          )}
        </div>
      </div>
    </Modal>
  );
}
