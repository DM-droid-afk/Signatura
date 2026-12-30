// Preferencias ligeras de la interfaz guardadas en localStorage.
// Los libros nunca viven aquí: viven en su carpeta local-first.

import type { RecentProject } from '../types';

const RECENTS_KEY = 'signatura.recent.v1';
const THEME_KEY = 'signatura.theme.v1';
const PREFS_KEY = 'signatura.prefs.v1';
const GOAL_KEY = 'signatura.goal.v1';

export type ThemeName = 'light' | 'dark' | 'amoled';

export function loadTheme(): ThemeName {
  try {
    const stored = localStorage.getItem(THEME_KEY);
    if (stored === 'light' || stored === 'dark' || stored === 'amoled') return stored;
  } catch {
    /* almacenamiento no disponible */
  }
  return window.matchMedia?.('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
}

export function saveTheme(theme: ThemeName): void {
  try {
    localStorage.setItem(THEME_KEY, theme);
  } catch {
    /* ignorar */
  }
}

export function applyTheme(theme: ThemeName): void {
  document.documentElement.dataset.theme = theme;
  document.documentElement.style.colorScheme = theme === 'light' ? 'light' : 'dark';
}

// ---------------------------------------------------------------------------
// Proyectos recientes
// ---------------------------------------------------------------------------

export function loadRecents(): RecentProject[] {
  try {
    const raw = localStorage.getItem(RECENTS_KEY);
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter(
        (item): item is RecentProject =>
          !!item &&
          typeof item === 'object' &&
          typeof (item as RecentProject).path === 'string' &&
          typeof (item as RecentProject).title === 'string',
      )
      .slice(0, 12);
  } catch {
    return [];
  }
}

export function storeRecents(recents: RecentProject[]): void {
  try {
    localStorage.setItem(RECENTS_KEY, JSON.stringify(recents.slice(0, 12)));
  } catch {
    /* ignorar */
  }
}

export function addRecent(entry: RecentProject): RecentProject[] {
  const current = loadRecents().filter(
    (item) => item.path.toLowerCase() !== entry.path.toLowerCase(),
  );
  const next = [entry, ...current].slice(0, 12);
  storeRecents(next);
  return next;
}

export function removeRecent(path: string): RecentProject[] {
  const next = loadRecents().filter(
    (item) => item.path.toLowerCase() !== path.toLowerCase(),
  );
  storeRecents(next);
  return next;
}

// ---------------------------------------------------------------------------
// Preferencias del taller
// ---------------------------------------------------------------------------

export interface WorkspacePrefs {
  leftOpen: boolean;
  rightOpen: boolean;
  inspectorTab: 'design' | 'notes' | 'citations' | 'stats' | 'preview';
  focusMode: boolean;
  typewriter: boolean;
  highlightActive: boolean;
}

export const DEFAULT_PREFS: WorkspacePrefs = {
  leftOpen: true,
  rightOpen: true,
  inspectorTab: 'design',
  focusMode: false,
  typewriter: false,
  highlightActive: false,
};

export function loadPrefs(): WorkspacePrefs {
  try {
    const raw = localStorage.getItem(PREFS_KEY);
    if (!raw) return { ...DEFAULT_PREFS };
    return { ...DEFAULT_PREFS, ...(JSON.parse(raw) as Partial<WorkspacePrefs>) };
  } catch {
    return { ...DEFAULT_PREFS };
  }
}

export function savePrefs(prefs: WorkspacePrefs): void {
  try {
    localStorage.setItem(PREFS_KEY, JSON.stringify(prefs));
  } catch {
    /* ignorar */
  }
}

// ---------------------------------------------------------------------------
// Meta diaria de palabras
// ---------------------------------------------------------------------------

export interface DailyGoalState {
  date: string;
  startWords: number;
  goal: number;
}

export function todayKey(): string {
  const d = new Date();
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export function loadDailyGoal(currentTotalWords: number): DailyGoalState {
  const today = todayKey();
  try {
    const raw = localStorage.getItem(GOAL_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as Partial<DailyGoalState>;
      if (parsed.date === today && typeof parsed.startWords === 'number') {
        return {
          date: today,
          startWords: parsed.startWords,
          goal: typeof parsed.goal === 'number' && parsed.goal > 0 ? parsed.goal : 500,
        };
      }
      return {
        date: today,
        startWords: currentTotalWords,
        goal: typeof parsed.goal === 'number' && parsed.goal > 0 ? parsed.goal : 500,
      };
    }
  } catch {
    /* ignorar */
  }
  return { date: today, startWords: currentTotalWords, goal: 500 };
}

export function saveDailyGoal(state: DailyGoalState): void {
  try {
    localStorage.setItem(GOAL_KEY, JSON.stringify(state));
  } catch {
    /* ignorar */
  }
}

// ---------------------------------------------------------------------------
// Búsqueda reciente / pestañas de vista previa
// ---------------------------------------------------------------------------

export function fileStem(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] ?? path;
}

export function parentDir(path: string): string {
  const normalized = path.replace(/[\\/]+$/, '');
  const idx = Math.max(normalized.lastIndexOf('/'), normalized.lastIndexOf('\\'));
  return idx > 0 ? normalized.slice(0, idx) : normalized;
}
