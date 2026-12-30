/** Marca de Signatura: tres líneas de texto y una rúbrica. */
export function BrandMark({ size = 22 }: { size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      aria-hidden
      className="brand-mark"
    >
      <rect x="1.25" y="1.25" width="21.5" height="21.5" rx="6" stroke="currentColor" strokeOpacity="0.28" />
      <path d="M6 7.25h9.5" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
      <path d="M6 11.75h7" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
      <path d="M6 16.25h4.2c2.2 0 3.6-1 4.9-2.5 1.1-1.2 2-2 3.3-2.2" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
    </svg>
  );
}
