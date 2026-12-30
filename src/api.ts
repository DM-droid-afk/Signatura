// Puente tipado entre la interfaz y los comandos Tauri de signatura-core.

import { invoke } from '@tauri-apps/api/core';
import type {
  ExportOutcome,
  ImportedAsset,
  NodeKind,
  Outline,
  PreviewResult,
  ProjectFile,
  ProjectPayload,
  ProjectSummaryEntry,
  ProseDoc,
  Reference,
  ResearchCard,
  ResearchKind,
  TemplateInfo,
} from './types';

/** Convierte cualquier error de Tauri (cadena o excepción) en texto legible. */
export function errorMessage(error: unknown): string {
  if (typeof error === 'string') return error;
  if (error instanceof Error) return error.message;
  if (error && typeof error === 'object' && 'message' in error) {
    return String((error as { message: unknown }).message);
  }
  return 'Ha ocurrido un error inesperado.';
}

/** Comprueba si la interfaz corre dentro del webview de Tauri. */
export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export interface CreateProjectInput {
  parentDir: string;
  title: string;
  subtitle: string;
  author: string;
  publisher: string;
  language: string;
  templateId: string;
}

export const api = {
  listTemplates: () => invoke<TemplateInfo[]>('list_templates'),

  defaultProjectsDir: () => invoke<string>('default_projects_dir'),

  availableFonts: () => invoke<string[]>('available_fonts'),

  createProject: (request: CreateProjectInput) =>
    invoke<ProjectPayload>('create_project', { request }),

  openProject: (path: string) => invoke<ProjectPayload>('open_project', { path }),

  closeProject: () => invoke<void>('close_project'),

  /** Resume varios libros en disco para la estantería de la pantalla de inicio. */
  projectSummaries: (paths: string[]) =>
    invoke<ProjectSummaryEntry[]>('project_summaries', { paths }),

  saveMeta: (meta: ProjectFile) => invoke<ProjectFile>('save_meta', { meta }),

  saveDocument: (id: string, document: ProseDoc) =>
    invoke<string>('save_document', { request: { id, document } }),

  addNode: (parent: string | null, kind: NodeKind, title: string) =>
    invoke<{ id: string; outline: Outline }>('add_node', {
      request: { parent, kind, title },
    }),

  renameNode: (id: string, title: string) => invoke<Outline>('rename_node', { id, title }),

  setNotes: (id: string, notes: string) => invoke<Outline>('set_notes', { id, notes }),

  setInclude: (id: string, include: boolean) =>
    invoke<Outline>('set_include', { id, include }),

  deleteNode: (id: string) => invoke<string[]>('delete_node', { id }),

  moveNode: (id: string, parent: string | null, index: number) =>
    invoke<Outline>('move_node', { request: { id, parent, index } }),

  createBackup: (label: string | null = null) => invoke<string>('create_backup', { label }),

  compilePreview: (scale?: number) =>
    invoke<PreviewResult>('compile_preview', { scale: scale ?? null }),

  exportPdf: (path: string) => invoke<ExportOutcome>('export_pdf', { request: { path } }),

  importImagePath: (path: string) => invoke<ImportedAsset>('import_image_path', { path }),

  importImageBase64: (name: string, data: string) =>
    invoke<ImportedAsset>('import_image_base64', { name, data }),

  readAsset: (path: string) => invoke<string>('read_asset', { path }),

  createResearchCard: (kind: ResearchKind, title: string) =>
    invoke<ResearchCard>('create_research_card', { request: { kind, title } }),

  saveResearchCard: (card: ResearchCard) =>
    invoke<ResearchCard[]>('save_research_card', { card }),

  deleteResearchCard: (id: string) =>
    invoke<ResearchCard[]>('delete_research_card', { id }),

  saveReference: (reference: Reference) =>
    invoke<Reference[]>('save_reference', { reference }),

  deleteReference: (id: string) => invoke<Reference[]>('delete_reference', { id }),

  importBibtex: (text: string) => invoke<Reference[]>('import_bibtex', { text }),

  importBibtexPath: (path: string) => invoke<Reference[]>('import_bibtex_path', { path }),

  exportBibtex: () => invoke<string>('export_bibtex'),

  saveBibtex: (path: string) => invoke<string>('save_bibtex', { path }),

  exportCoverPdf: (path: string) => invoke<string>('export_cover_pdf', { path }),

  exportCoverPng: (path: string, scale?: number) =>
    invoke<string>('export_cover_png', { path, scale: scale ?? null }),

  exportMarkdown: (path: string) => invoke<string>('export_markdown', { path }),

  exportHtml: (path: string) => invoke<string>('export_html', { path }),

  exportEpub: (path: string) => invoke<string>('export_epub', { path }),

  exportDocx: (path: string) => invoke<string>('export_docx', { path }),
};
