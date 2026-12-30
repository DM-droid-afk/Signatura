// Slug de carpeta idéntico al del núcleo Rust (`slugify`), para poder mostrar
// al usuario el nombre exacto de la carpeta antes de crear el libro.

const RESERVED = new Set([
  'CON', 'PRN', 'AUX', 'NUL',
  'COM1', 'COM2', 'COM3', 'COM4', 'COM5', 'COM6', 'COM7', 'COM8', 'COM9',
  'LPT1', 'LPT2', 'LPT3', 'LPT4', 'LPT5', 'LPT6', 'LPT7', 'LPT8', 'LPT9',
]);

const ACCENTS: Record<string, string> = {
  á: 'a', à: 'a', ä: 'a', â: 'a', ã: 'a', å: 'a',
  é: 'e', è: 'e', ë: 'e', ê: 'e',
  í: 'i', ì: 'i', ï: 'i', î: 'i',
  ó: 'o', ò: 'o', ö: 'o', ô: 'o', õ: 'o',
  ú: 'u', ù: 'u', ü: 'u', û: 'u',
  ñ: 'n', ç: 'c',
};

/** Pliega un carácter a minúscula ASCII conservando la longitud (1 → 1). */
export function foldChar(ch: string): string {
  const lower = ch.toLowerCase();
  if (ACCENTS[lower]) return ACCENTS[lower];
  if (/[a-z0-9]/.test(lower)) return lower;
  return '';
}

/** Cadena plegada para búsquedas insensibles a mayúsculas y tildes. */
export function foldText(text: string): string {
  let out = '';
  for (const ch of text) {
    const folded = foldChar(ch);
    out += folded === '' ? ch.toLowerCase() : folded;
  }
  return out;
}

export function slugify(input: string): string {
  let out = '';
  let lastDash = false;
  for (const ch of input) {
    const mapped = foldChar(ch);
    if (mapped) {
      out += mapped;
      lastDash = false;
    } else if (!lastDash && out.length > 0) {
      out += '-';
      lastDash = true;
    }
  }
  let slug = out.replace(/^-+|-+$/g, '');
  slug = Array.from(slug).slice(0, 64).join('').replace(/-+$/g, '');
  if (!slug) slug = 'libro-sin-titulo';
  if (RESERVED.has(slug.toUpperCase())) slug = `libro-${slug}`;
  return slug;
}
