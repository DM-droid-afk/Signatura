// Estadísticas de escritura calculadas en el cliente (espejo de las del núcleo).

import type { DocStats, ProseDoc, ProseNode } from '../types';

const EMPTY: DocStats = {
  words: 0,
  characters: 0,
  characters_no_spaces: 0,
  paragraphs: 0,
  reading_minutes: 0,
};

export function computeStats(doc: ProseDoc | undefined): DocStats {
  const stats: DocStats = { ...EMPTY };
  if (!doc) return stats;
  const visit = (nodes: ProseNode[] | undefined) => {
    if (!nodes) return;
    for (const node of nodes) {
      if (typeof node.text === 'string') {
        const trimmed = node.text.trim();
        const words = trimmed ? trimmed.split(/\s+/).length : 0;
        stats.words += words;
        for (const ch of node.text) {
          stats.characters += 1;
          if (!/\s/.test(ch)) stats.characters_no_spaces += 1;
        }
      }
      if (node.type === 'paragraph' || node.type === 'heading') {
        stats.paragraphs += 1;
      }
      if (node.content?.length) visit(node.content);
    }
  };
  visit(doc.content);
  stats.reading_minutes = stats.words > 0 ? Math.ceil(stats.words / 220) : 0;
  return stats;
}

export function addStats(a: DocStats, b: DocStats): DocStats {
  return {
    words: a.words + b.words,
    characters: a.characters + b.characters,
    characters_no_spaces: a.characters_no_spaces + b.characters_no_spaces,
    paragraphs: a.paragraphs + b.paragraphs,
    reading_minutes: a.reading_minutes + b.reading_minutes,
  };
}

export function formatNumber(value: number): string {
  return new Intl.NumberFormat('es-ES').format(value);
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function relativeTime(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return '';
  const diff = Date.now() - date.getTime();
  const minutes = Math.round(diff / 60000);
  if (minutes < 1) return 'hace un momento';
  if (minutes < 60) return `hace ${minutes} min`;
  const hours = Math.round(minutes / 60);
  if (hours < 24) return `hace ${hours} h`;
  const days = Math.round(hours / 24);
  if (days < 30) return `hace ${days} d`;
  return date.toLocaleDateString('es-ES', { day: 'numeric', month: 'short', year: 'numeric' });
}
