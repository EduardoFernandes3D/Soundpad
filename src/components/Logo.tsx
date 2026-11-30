export function Logo({ size = 24 }: { size?: number }) {
  return (
    <svg width={(size * 30) / 24} height={size} viewBox="0 0 30 24" aria-hidden>
      <rect x="0" y="9" width="3" height="6" rx="1.5" fill="#5865F2" />
      <rect x="6" y="5" width="3" height="14" rx="1.5" fill="#5865F2" />
      <rect x="12" y="0" width="3" height="24" rx="1.5" fill="#5865F2" />
      <rect x="18" y="4" width="3" height="16" rx="1.5" fill="#5865F2" />
      <rect x="24" y="8" width="3" height="8" rx="1.5" fill="#5865F2" />
    </svg>
  );
}
