// Ajustes de la aplicación Signatura.
//
// Viven en localStorage (nunca en la carpeta del libro). Cada ajuste tiene un
// valor por defecto y se carga combinando lo guardado con los defaults, de modo
// que versiones futuras añadan campos sin romper preferencias antiguas.

const SETTINGS_KEY = 'signatura.settings.v1';

export type ThemeSetting = 'light' | 'dark' | 'amoled' | 'system';
export type SmartQuotes = 'none' | 'latin' | 'english';
export type FocusHide = 'panels' | 'topbar' | 'both' | 'counter';

export interface AppSettings {
  // — Editor y escritura —
  /** Opacidad del texto inactivo al resaltar el párrafo activo (0.1–1). */
  dimOpacity: number;
  /** Desplazamiento vertical del cursor en modo máquina de escribir (0–0.5). */
  typewriterOffset: number;
  spellcheck: boolean;
  spellcheckLanguage: string;
  smartQuotes: SmartQuotes;
  smartEllipsis: boolean;
  smartDash: boolean;
  /** Qué oculta el Modo Enfoque. */
  focusHide: FocusHide;

  // — Interfaz y animaciones —
  /** Interruptor maestro de animaciones y transiciones. */
  animations: boolean;
  theme: ThemeSetting;
  /** Escala de la interfaz (menús y barras), 0.8–1.3. */
  uiScale: number;
  /** Si los paneles laterales arrancan abiertos al abrir un libro. */
  panelsOpenByDefault: boolean;

  // — Guardado, respaldos y archivos —
  /** Pausa (ms) sin teclear antes de autoguardar. */
  autosaveDelay: number;
  /** Crear respaldo automático al cerrar un libro. */
  autoBackupOnClose: boolean;
  /** Reabrir el último libro al iniciar. */
  openLastBook: boolean;

  // — Metas y estadísticas —
  /** Palabras por minuto para el tiempo de lectura estimado. */
  readingSpeed: number;
  /** Incluir preliminares y apéndices en el conteo total. */
  countFrontMatter: boolean;

  // — General —
  interfaceLanguage: string;
}

export const DEFAULT_SETTINGS: AppSettings = {
  dimOpacity: 0.42,
  typewriterOffset: 0.42,
  spellcheck: true,
  spellcheckLanguage: 'es',
  smartQuotes: 'latin',
  smartEllipsis: true,
  smartDash: true,
  focusHide: 'panels',

  animations: true,
  theme: 'system',
  uiScale: 1,
  panelsOpenByDefault: true,

  autosaveDelay: 550,
  autoBackupOnClose: true,
  openLastBook: false,

  readingSpeed: 220,
  countFrontMatter: true,

  interfaceLanguage: 'es',
};

export function loadSettings(): AppSettings {
  try {
    const raw = localStorage.getItem(SETTINGS_KEY);
    if (!raw) return { ...DEFAULT_SETTINGS };
    const parsed = JSON.parse(raw) as Partial<AppSettings>;
    return { ...DEFAULT_SETTINGS, ...parsed };
  } catch {
    return { ...DEFAULT_SETTINGS };
  }
}

export function saveSettings(settings: AppSettings): void {
  try {
    localStorage.setItem(SETTINGS_KEY, JSON.stringify(settings));
  } catch {
    /* almacenamiento no disponible */
  }
}

export function resetSettings(): AppSettings {
  try {
    localStorage.removeItem(SETTINGS_KEY);
  } catch {
    /* ignorar */
  }
  return { ...DEFAULT_SETTINGS };
}

/** Resuelve el tema efectivo cuando el ajuste es «system». */
export function resolveTheme(theme: ThemeSetting): 'light' | 'dark' | 'amoled' {
  if (theme !== 'system') return theme;
  return window.matchMedia?.('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
}

/** Etiqueta legible de un idioma para los selectores. */
export const LANGUAGE_OPTIONS: { code: string; label: string }[] = [
  { code: 'es', label: 'Español' },
  { code: 'en', label: 'English' },
  { code: 'fr', label: 'Français' },
  { code: 'de', label: 'Deutsch' },
  { code: 'it', label: 'Italiano' },
  { code: 'pt', label: 'Português' },
];
