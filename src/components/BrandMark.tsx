/** Marca de Signatura: tres líneas de texto y una rúbrica. */
export function BrandMark({
  size = 22,
  animated = false,
}: {
  size?: number;
  /** Dibuja los trazos al montar (se usa en la intro de arranque). */
  animated?: boolean;
}) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      aria-hidden
      className={`brand-mark ${animated ? 'is-animating' : ''}`}
    >
      <rect
        className="mark-frame"
        pathLength={animated ? 1 : undefined}
        x="1.25"
        y="1.25"
        width="21.5"
        height="21.5"
        rx="6"
        stroke="currentColor"
        strokeOpacity="0.28"
      />
      <path
        className="mark-line mark-line-1"
        pathLength={animated ? 1 : undefined}
        d="M6 7.25h9.5"
        stroke="currentColor"
        strokeWidth="1.5"
        strokeLinecap="round"
      />
      <path
        className="mark-line mark-line-2"
        pathLength={animated ? 1 : undefined}
        d="M6 11.75h7"
        stroke="currentColor"
        strokeWidth="1.5"
        strokeLinecap="round"
      />
      <path
        className="mark-line mark-line-3"
        pathLength={animated ? 1 : undefined}
        d="M6 16.25h4.2c2.2 0 3.6-1 4.9-2.5 1.1-1.2 2-2 3.3-2.2"
        stroke="currentColor"
        strokeWidth="1.5"
        strokeLinecap="round"
      />
    </svg>
  );
}
