// Tipos y utilidades de imágenes del libro.
//
// Cada imagen vive como un nodo `image` de ProseMirror cuyo atributo `src` es
// una ruta relativa portable (`assets/nombre.png`). El binario se copia a la
// carpeta `assets/` del proyecto y Typst lo resuelve al componer el PDF.

export type ImageAlign = 'left' | 'center' | 'right';

export interface ImageAttrs {
  src: string;
  alt: string;
  caption: string;
  align: ImageAlign;
  /** Ancho como porcentaje del ancho de columna (1–100). */
  width: number;
}

/** Datos que el editor necesita para abrir el panel de una imagen. */
export interface ImageEditInfo extends ImageAttrs {
  pos: number;
}

export interface SignaturaImageOptions {
  onEdit: (image: ImageEditInfo) => void;
  HTMLAttributes: Record<string, unknown>;
}

/** Extensiones de archivo que aceptamos al importar una imagen. */
export const IMAGE_EXTENSIONS = ['png', 'jpg', 'jpeg', 'gif', 'webp', 'svg'];

export function isImageFile(file: File): boolean {
  if (file.type.startsWith('image/')) return true;
  const dot = file.name.lastIndexOf('.');
  if (dot < 0) return false;
  return IMAGE_EXTENSIONS.includes(file.name.slice(dot + 1).toLowerCase());
}

/** Lee un archivo como data URL (el núcleo acepta el prefijo «data:…;base64,»). */
export function fileToDataUrl(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(reader.error ?? new Error('No se pudo leer la imagen.'));
    reader.readAsDataURL(file);
  });
}
