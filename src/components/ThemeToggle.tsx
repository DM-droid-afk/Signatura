import { CircleDot, MonitorSmartphone, Moon, Sun } from 'lucide-react';
import { useSettings } from '../lib/SettingsContext';
import { resolveTheme, type ThemeSetting } from '../lib/settings';

const ORDER: ThemeSetting[] = ['light', 'dark', 'amoled', 'system'];
const LABEL: Record<ThemeSetting, string> = {
  light: 'Papel',
  dark: 'Carbón',
  amoled: 'Negro puro',
  system: 'Sistema',
};

/** Botón que recorre los temas editoriales de Signatura. */
export function ThemeToggle() {
  const { settings, update } = useSettings();
  const current = settings.theme;
  const next = ORDER[(ORDER.indexOf(current) + 1) % ORDER.length];
  const resolved = resolveTheme(current);
  const icon =
    current === 'system' ? (
      <MonitorSmartphone size={17} />
    ) : resolved === 'light' ? (
      <Sun size={17} />
    ) : resolved === 'dark' ? (
      <Moon size={17} />
    ) : (
      <CircleDot size={17} />
    );
  return (
    <button
      type="button"
      className="icon-btn"
      title={`Tema: ${LABEL[current]} · cambiar a ${LABEL[next]}`}
      aria-label={`Tema ${LABEL[current]}. Cambiar a ${LABEL[next]}`}
      onClick={() => update('theme', next)}
    >
      {icon}
    </button>
  );
}
