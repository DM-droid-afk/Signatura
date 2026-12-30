import { Moon, Sun, CircleDot } from 'lucide-react';
import type { ThemeName } from '../lib/storage';

const ORDER: ThemeName[] = ['light', 'dark', 'amoled'];
const LABEL: Record<ThemeName, string> = {
  light: 'Papel',
  dark: 'Carbón',
  amoled: 'Negro puro',
};

/** Botón que recorre los tres temas editoriales de Signatura. */
export function ThemeToggle({
  theme,
  onChange,
}: {
  theme: ThemeName;
  onChange: (theme: ThemeName) => void;
}) {
  const next = ORDER[(ORDER.indexOf(theme) + 1) % ORDER.length];
  return (
    <button
      type="button"
      className="icon-btn"
      title={`Tema: ${LABEL[theme]} · cambiar a ${LABEL[next]}`}
      aria-label={`Tema ${LABEL[theme]}. Cambiar a ${LABEL[next]}`}
      onClick={() => onChange(next)}
    >
      {theme === 'light' ? <Sun size={17} /> : theme === 'dark' ? <Moon size={17} /> : <CircleDot size={17} />}
    </button>
  );
}
