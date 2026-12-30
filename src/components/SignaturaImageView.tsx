import { useEffect, useState } from 'react';
import { NodeViewWrapper, type NodeViewProps } from '@tiptap/react';
import { api, errorMessage } from '../api';
import type { ImageAlign, SignaturaImageOptions } from '../lib/images';

// Caché de data URLs por ruta para no volver a pedir la misma imagen.
const urlCache = new Map<string, string>();

/** Vista previa de una imagen del libro dentro del editor. */
export function SignaturaImageView({ node, getPos, extension, selected }: NodeViewProps) {
  const src = typeof node.attrs.src === 'string' ? node.attrs.src : '';
  const alt = typeof node.attrs.alt === 'string' ? node.attrs.alt : '';
  const caption = typeof node.attrs.caption === 'string' ? node.attrs.caption : '';
  const align: ImageAlign =
    node.attrs.align === 'left' || node.attrs.align === 'right' ? node.attrs.align : 'center';
  const width = typeof node.attrs.width === 'number' ? node.attrs.width : 100;

  const [dataUrl, setDataUrl] = useState<string | null>(urlCache.get(src) ?? null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!src) {
      setDataUrl(null);
      return;
    }
    const cached = urlCache.get(src);
    if (cached) {
      setDataUrl(cached);
      setError(null);
      return;
    }
    let cancelled = false;
    api
      .readAsset(src)
      .then((url) => {
        if (cancelled) return;
        urlCache.set(src, url);
        setDataUrl(url);
        setError(null);
      })
      .catch((cause) => {
        if (!cancelled) setError(errorMessage(cause));
      });
    return () => {
      cancelled = true;
    };
  }, [src]);

  const openEditor = () => {
    const pos = getPos();
    if (typeof pos !== 'number') return;
    const options = extension.options as SignaturaImageOptions;
    options.onEdit({ src, alt, caption, align, width, pos });
  };

  return (
    <NodeViewWrapper
      as="div"
      className={`sig-image align-${align} ${selected ? 'is-selected' : ''}`}
    >
      <figure
        className="sig-image-figure"
        style={{ width: `${Math.min(Math.max(width, 10), 100)}%` }}
        onClick={openEditor}
        title="Clic para ajustar pie, alineación y tamaño"
      >
        {dataUrl ? (
          <img src={dataUrl} alt={alt} draggable={false} />
        ) : error ? (
          <span className="sig-image-state is-error">Imagen no disponible · {error}</span>
        ) : (
          <span className="sig-image-state">Cargando imagen…</span>
        )}
        {caption.trim() && <figcaption className="sig-image-caption">{caption}</figcaption>}
      </figure>
    </NodeViewWrapper>
  );
}
