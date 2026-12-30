/** Comprobación de actualizaciones: GitHub sólo indica si hay release nueva. */

export const APP_VERSION = '0.1.0';
/** Repositorio que se consulta únicamente para detectar la última release. */
export const REPOSITORY = 'DM-droid-afk/Signatura';
export const LATEST_RELEASE_API = `https://api.github.com/repos/${REPOSITORY}/releases/latest`;
/** Web oficial desde la que se descargan las actualizaciones. */
export const OFFICIAL_SITE = 'https://signatura.site.je/';

export interface UpdateCheck {
  kind: 'available' | 'latest' | 'none';
  latestVersion: string;
  publishedAt: string;
}

/** Quita la «v» inicial y espacios de una etiqueta de versión. */
export function normalizeVersion(tag: string): string {
  return tag.trim().replace(/^v/i, '');
}

function versionParts(version: string): number[] {
  return normalizeVersion(version)
    .split(/[.\-+]/)
    .slice(0, 3)
    .map((part) => {
      const value = Number.parseInt(part, 10);
      return Number.isFinite(value) ? value : 0;
    });
}

/** Devuelve >0 si `a` es más nueva que `b`, 0 si son iguales y <0 si es menor. */
export function compareVersions(a: string, b: string): number {
  const left = versionParts(a);
  const right = versionParts(b);
  for (let index = 0; index < 3; index += 1) {
    const diff = (left[index] ?? 0) - (right[index] ?? 0);
    if (diff !== 0) return diff;
  }
  return 0;
}

/** Consulta la última release publicada en el repositorio. */
export async function checkForUpdates(current = APP_VERSION): Promise<UpdateCheck> {
  const response = await fetch(LATEST_RELEASE_API, {
    headers: { Accept: 'application/vnd.github+json' },
    cache: 'no-store',
  });
  // 404: el repositorio todavía no tiene ninguna release publicada.
  if (response.status === 404) {
    return { kind: 'none', latestVersion: '', publishedAt: '' };
  }
  if (!response.ok) {
    throw new Error(`GitHub respondió ${response.status}`);
  }
  const data = (await response.json()) as {
    tag_name?: string;
    name?: string;
    published_at?: string;
  };
  const latestVersion = normalizeVersion(data.tag_name || data.name || '');
  if (!latestVersion) {
    return { kind: 'none', latestVersion: '', publishedAt: '' };
  }
  return {
    kind: compareVersions(latestVersion, current) > 0 ? 'available' : 'latest',
    latestVersion,
    publishedAt: data.published_at ?? '',
  };
}
