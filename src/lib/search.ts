// Búsqueda global instantánea sobre títulos, texto de capítulos, notas y
// fichas de investigación.

import type { Outline, OutlineNode, ProseDoc, ResearchCard, SearchHit } from '../types';
import { foldText } from './slug';
import { plainText, walkOutline } from './tree';

function makeSnippet(text: string, matchStart: number, matchLength: number): string {
  const clean = text.replace(/\s+/g, ' ');
  // El texto plegado conserva índices, pero los saltos múltiples cambian la
  // longitud al colapsarlos; recortamos con holgura y mostramos un fragmento
  // legible alrededor de la primera aparición.
  const foldedClean = foldText(clean);
  let idx = foldedClean.indexOf(foldText(text.slice(matchStart, matchStart + matchLength)));
  if (idx < 0) idx = Math.max(0, matchStart);
  const start = Math.max(0, idx - 38);
  const end = Math.min(clean.length, idx + matchLength + 64);
  const prefix = start > 0 ? '… ' : '';
  const suffix = end < clean.length ? ' …' : '';
  return prefix + clean.slice(start, end) + suffix;
}

export function globalSearch(
  outline: Outline,
  documents: Record<string, ProseDoc>,
  rawQuery: string,
  limit = 40,
): SearchHit[] {
  const query = foldText(rawQuery.trim());
  if (query.length === 0) return [];
  const hits: SearchHit[] = [];

  walkOutline(outline.nodes, (node, _depth, parent) => {
    if (hits.length >= limit || !node.include_in_export) return;

    // Ruta de ancestros para dar contexto al resultado.
    const trail: string[] = [];
    const collectTrail = (current: OutlineNode | null) => {
      if (!current) return;
      const path = findPathTitles(outline.nodes, current.id);
      trail.push(...path.slice(0, -1));
    };
    collectTrail(parent);

    const titleFolded = foldText(node.title);
    const titleIndex = titleFolded.indexOf(query);
    if (titleIndex >= 0) {
      hits.push({
        node,
        path: trail,
        snippet: '',
        where: 'title',
      });
      return;
    }

    const text = plainText(documents[node.id]);
    const textFolded = foldText(text);
    const textIndex = textFolded.indexOf(query);
    if (textIndex >= 0) {
      hits.push({
        node,
        path: trail,
        snippet: makeSnippet(text, textIndex, query.length),
        where: 'text',
      });
      return;
    }

    const notesFolded = foldText(node.notes);
    const notesIndex = notesFolded.indexOf(query);
    if (notesIndex >= 0) {
      hits.push({
        node,
        path: trail,
        snippet: makeSnippet(node.notes, notesIndex, query.length),
        where: 'notes',
      });
    }
  });

  return hits;
}

export interface ResearchSearchHit {
  card: ResearchCard;
  snippet: string;
  where: 'title' | 'body' | 'tags';
}

/** Busca en el título, cuerpo y etiquetas de las fichas de investigación. */
export function searchResearch(
  research: ResearchCard[],
  rawQuery: string,
  limit = 12,
): ResearchSearchHit[] {
  const query = foldText(rawQuery.trim());
  if (query.length === 0) return [];
  const hits: ResearchSearchHit[] = [];
  for (const card of research) {
    if (hits.length >= limit) break;

    const titleIndex = foldText(card.title).indexOf(query);
    if (titleIndex >= 0) {
      hits.push({ card, snippet: '', where: 'title' });
      continue;
    }

    const bodyIndex = foldText(card.body).indexOf(query);
    if (bodyIndex >= 0) {
      hits.push({ card, snippet: makeSnippet(card.body, bodyIndex, query.length), where: 'body' });
      continue;
    }

    const tags = card.tags.join(', ');
    const tagIndex = foldText(tags).indexOf(query);
    if (tagIndex >= 0) {
      hits.push({ card, snippet: makeSnippet(tags, tagIndex, query.length), where: 'tags' });
    }
  }
  return hits;
}

function findPathTitles(nodes: OutlineNode[], id: string, trail: string[] = []): string[] {
  for (const node of nodes) {
    const title = node.title.trim() || 'Sin título';
    if (node.id === id) return [...trail, title];
    if (node.children.length > 0) {
      const found = findPathTitles(node.children, id, [...trail, title]);
      if (found.length > 0) return found;
    }
  }
  return [];
}
