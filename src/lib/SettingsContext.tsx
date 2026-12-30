import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from 'react';
import {
  type AppSettings,
  loadSettings,
  resetSettings,
  resolveTheme,
  saveSettings,
} from './settings';

interface SettingsContextValue {
  settings: AppSettings;
  /** Actualiza una clave concreta y la persiste. */
  update: <K extends keyof AppSettings>(key: K, value: AppSettings[K]) => void;
  reset: () => void;
}

const SettingsContext = createContext<SettingsContextValue | null>(null);

export function SettingsProvider({ children }: { children: ReactNode }) {
  const [settings, setSettings] = useState<AppSettings>(() => loadSettings());

  const update = useCallback(<K extends keyof AppSettings>(key: K, value: AppSettings[K]) => {
    setSettings((current) => {
      const next = { ...current, [key]: value };
      saveSettings(next);
      return next;
    });
  }, []);

  const reset = useCallback(() => {
    setSettings(resetSettings());
  }, []);

  // Tema: resuelve «system» y reacciona a los cambios del sistema operativo.
  useEffect(() => {
    const apply = () => {
      const resolved = resolveTheme(settings.theme);
      document.documentElement.dataset.theme = resolved;
      document.documentElement.style.colorScheme = resolved === 'light' ? 'light' : 'dark';
    };
    apply();
    if (settings.theme !== 'system') return;
    const query = window.matchMedia?.('(prefers-color-scheme: dark)');
    if (!query) return;
    const listener = () => apply();
    query.addEventListener('change', listener);
    return () => query.removeEventListener('change', listener);
  }, [settings.theme]);

  // Animaciones: clase global que las apaga o enciende.
  useEffect(() => {
    document.documentElement.dataset.animations = settings.animations ? 'on' : 'off';
  }, [settings.animations]);

  // Escala de la interfaz.
  useEffect(() => {
    const scale = Math.min(1.3, Math.max(0.8, settings.uiScale));
    document.documentElement.style.fontSize = `${100 * scale}%`;
    return () => {
      document.documentElement.style.fontSize = '';
    };
  }, [settings.uiScale]);

  const value = useMemo(() => ({ settings, update, reset }), [settings, update, reset]);
  return <SettingsContext.Provider value={value}>{children}</SettingsContext.Provider>;
}

export function useSettings(): SettingsContextValue {
  const context = useContext(SettingsContext);
  if (!context) {
    throw new Error('useSettings debe usarse dentro de <SettingsProvider>.');
  }
  return context;
}
