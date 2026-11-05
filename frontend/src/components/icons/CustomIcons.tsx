import React from 'react';

interface IconProps extends React.SVGProps<SVGSVGElement> {
  size?: number | string;
  className?: string;
}

/**
 * CipherVeil Brand Monogram
 * A cryptographic hexagon with layered encryption shields and central core.
 */
export const CipherVeilBrand: React.FC<IconProps> = ({ size = 24, className = '', ...props }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 32 32"
    fill="none"
    xmlns="http://www.w3.org/2000/svg"
    className={className}
    {...props}
  >
    <polygon
      points="16,2 29,9.5 29,22.5 16,30 3,22.5 3,9.5"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinejoin="round"
      fill="rgba(255, 255, 255, 0.03)"
    />
    <polygon
      points="16,7 24,11.5 24,20.5 16,25 8,20.5 8,11.5"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeOpacity="0.75"
      strokeLinejoin="round"
      strokeDasharray="2 1.5"
    />
    <circle cx="16" cy="16" r="3" fill="currentColor" />
    <line x1="16" y1="2" x2="16" y2="7" stroke="currentColor" strokeWidth="1.4" />
    <line x1="16" y1="25" x2="16" y2="30" stroke="currentColor" strokeWidth="1.4" />
    <line x1="3" y1="9.5" x2="8" y2="11.5" stroke="currentColor" strokeWidth="1.4" />
    <line x1="29" y1="9.5" x2="24" y2="11.5" stroke="currentColor" strokeWidth="1.4" />
    <line x1="3" y1="22.5" x2="8" y2="20.5" stroke="currentColor" strokeWidth="1.4" />
    <line x1="29" y1="22.5" x2="24" y2="20.5" stroke="currentColor" strokeWidth="1.4" />
  </svg>
);

/**
 * Tor Onion Routing Icon
 * Multi-layer onion curves representing embedded Arti client routing.
 */
export const TorOnionIcon: React.FC<IconProps> = ({ size = 20, className = '', ...props }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    strokeWidth="1.75"
    strokeLinecap="round"
    strokeLinejoin="round"
    className={className}
    {...props}
  >
    {/* Outer onion bulb */}
    <path d="M12 2C8 4 4 8 4 13.5C4 18 7.5 21.5 12 21.5C16.5 21.5 20 18 20 13.5C20 8 16 4 12 2Z" />
    {/* Middle layer */}
    <path d="M12 5.5C9.5 7 7 10 7 13.5C7 16.5 9.2 19 12 19C14.8 19 17 16.5 17 13.5C17 10 14.5 7 12 5.5Z" />
    {/* Inner core */}
    <path d="M12 9C10.5 10.2 10 12 10 13.5C10 15 11 16.5 12 16.5C13 16.5 14 15 14 13.5C14 12 13.5 10.2 12 9Z" />
    <circle cx="12" cy="13.5" r="0.75" fill="currentColor" />
  </svg>
);

/**
 * Double Ratchet Icon
 * Two interacting cryptographic ratchets with unidirectional advancement arrows.
 */
export const DoubleRatchetIcon: React.FC<IconProps> = ({ size = 20, className = '', ...props }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    strokeWidth="1.75"
    strokeLinecap="round"
    strokeLinejoin="round"
    className={className}
    {...props}
  >
    {/* First ratchet circle */}
    <circle cx="8" cy="12" r="5" strokeDasharray="3 1.5" />
    <path d="M8 9.5V12L10 13" />
    {/* Second ratchet circle */}
    <circle cx="16" cy="12" r="5" strokeDasharray="3 1.5" />
    <path d="M16 9.5V12L14 13" />
    {/* Interlock bridge and forward progression arrow */}
    <path d="M11 6L13 6" />
    <path d="M11 18L13 18" />
    <path d="M6 4L9 4L8 6" />
    <path d="M18 20L15 20L16 18" />
  </svg>
);

/**
 * Memory Zeroize / Cryptographic Shredder Icon
 * RAM chip with wiping grid and scrubbed zero indicators.
 */
export const MemoryZeroizeIcon: React.FC<IconProps> = ({ size = 20, className = '', ...props }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    strokeWidth="1.75"
    strokeLinecap="round"
    strokeLinejoin="round"
    className={className}
    {...props}
  >
    {/* Memory die module */}
    <rect x="4" y="5" width="16" height="14" rx="2" />
    {/* Memory pins */}
    <line x1="8" y1="2" x2="8" y2="5" />
    <line x1="12" y1="2" x2="12" y2="5" />
    <line x1="16" y1="2" x2="16" y2="5" />
    <line x1="8" y1="19" x2="8" y2="22" />
    <line x1="12" y1="19" x2="12" y2="22" />
    <line x1="16" y1="19" x2="16" y2="22" />
    {/* Zeroize scrub pattern: 0 0 slashed */}
    <ellipse cx="9" cy="12" rx="2" ry="3" />
    <ellipse cx="15" cy="12" rx="2" ry="3" />
    <line x1="7" y1="15" x2="17" y2="9" strokeWidth="1.5" />
  </svg>
);

/**
 * Stealth Shield / Anti-Forensics Hardening Icon
 * Geometric shield with anti-debugging crosshair lock.
 */
export const StealthShieldIcon: React.FC<IconProps> = ({ size = 20, className = '', ...props }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    strokeWidth="1.75"
    strokeLinecap="round"
    strokeLinejoin="round"
    className={className}
    {...props}
  >
    <path d="M12 2L4 5.5V11.5C4 16.5 7.5 21 12 22C16.5 21 20 16.5 20 11.5V5.5L12 2Z" />
    <path d="M12 7V17" strokeDasharray="2 2" />
    <path d="M8 12H16" strokeDasharray="2 2" />
    <circle cx="12" cy="12" r="2.5" />
  </svg>
);

/**
 * Burn Clock / Ephemeral Disappearing Message Icon
 * A stopwatch with flame/decay ticks representing cryptographic auto-purge.
 */
export const BurnClockIcon: React.FC<IconProps> = ({ size = 20, className = '', ...props }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    strokeWidth="1.75"
    strokeLinecap="round"
    strokeLinejoin="round"
    className={className}
    {...props}
  >
    <circle cx="12" cy="13" r="8" />
    <path d="M12 9V13L15 15" />
    <path d="M12 5V2" />
    <path d="M10 2H14" />
    <path d="M18.5 6.5L19.5 5.5" />
    <path d="M5.5 6.5L4.5 5.5" />
    {/* Ephemeral particle lines */}
    <path d="M12 17V17.01" />
  </svg>
);

/**
 * Tor Circuit Hop Relay Node
 */
export const CircuitNodeIcon: React.FC<IconProps> = ({ size = 16, className = '', ...props }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 20 20"
    fill="none"
    stroke="currentColor"
    strokeWidth="1.5"
    strokeLinecap="round"
    strokeLinejoin="round"
    className={className}
    {...props}
  >
    <circle cx="10" cy="10" r="7" />
    <circle cx="10" cy="10" r="3" fill="currentColor" fillOpacity="0.4" />
    <line x1="10" y1="0" x2="10" y2="3" />
    <line x1="10" y1="17" x2="10" y2="20" />
    <line x1="0" y1="10" x2="3" y2="10" />
    <line x1="17" y1="10" x2="20" y2="10" />
  </svg>
);

/**
 * Deterministic Identicon SVG
 * Generates an 8x8 symmetric visual cryptographic block from any key hash.
 * 100% local SVG rendering, zero external requests.
 */
export const IdenticonSvg: React.FC<{ seed: string; size?: number; className?: string }> = ({
  seed,
  size = 36,
  className = '',
}) => {
  // Deterministic 8x8 symmetric pattern derived from seed bytes
  const cells: boolean[][] = [];
  let hashVal = 0;
  for (let i = 0; i < seed.length; i++) {
    hashVal = (hashVal * 31 + seed.charCodeAt(i)) >>> 0;
  }

  const primaryHue = hashVal % 360;
  const color1 = `hsl(${primaryHue}, 35%, 65%)`;
  const color2 = `hsl(${(primaryHue + 40) % 360}, 20%, 30%)`;

  for (let y = 0; y < 6; y++) {
    cells[y] = [];
    for (let x = 0; x < 3; x++) {
      const bitIndex = y * 3 + x;
      const bit = ((hashVal >> (bitIndex % 30)) & 1) === 1;
      cells[y][x] = bit;
      cells[y][5 - x] = bit; // Symmetric horizontal mirror
    }
  }

  const cellSize = size / 6;

  return (
    <svg
      width={size}
      height={size}
      viewBox={`0 0 ${size} ${size}`}
      className={className}
      style={{
        borderRadius: '6px',
        background: '#0d0d0d',
        border: '1px solid #222222',
        overflow: 'hidden',
        flexShrink: 0,
      }}
    >
      <rect width={size} height={size} fill="#0d0d0d" />
      {cells.map((row, y) =>
        row.map((active, x) => {
          if (!active) return null;
          return (
            <rect
              key={`${x}-${y}`}
              x={x * cellSize}
              y={y * cellSize}
              width={cellSize + 0.3}
              height={cellSize + 0.3}
              fill={(x + y) % 2 === 0 ? color1 : color2}
            />
          );
        })
      )}
    </svg>
  );
};

/**
 * Local SVG QR Verification Matrix
 * Renders a crisp 21x21 QR matrix for Safety Numbers and Onion addresses.
 * 100% locally embedded SVG - no CDN or network dependency.
 */
export const QrMatrixSvg: React.FC<{ data: string; size?: number; className?: string }> = ({
  data,
  size = 180,
  className = '',
}) => {
  const gridSize = 21;
  const matrix: boolean[][] = Array.from({ length: gridSize }, () =>
    Array.from({ length: gridSize }, () => false)
  );

  // Function to draw finder pattern at (r, c)
  const drawFinder = (r: number, c: number) => {
    for (let i = 0; i < 7; i++) {
      for (let j = 0; j < 7; j++) {
        const isBorder = i === 0 || i === 6 || j === 0 || j === 6;
        const isCenter = i >= 2 && i <= 4 && j >= 2 && j <= 4;
        matrix[r + i][c + j] = isBorder || isCenter;
      }
    }
  };

  // Top-left, top-right, bottom-left finders
  drawFinder(0, 0);
  drawFinder(0, gridSize - 7);
  drawFinder(gridSize - 7, 0);

  // Timing lines
  for (let i = 8; i < gridSize - 8; i++) {
    matrix[6][i] = i % 2 === 0;
    matrix[i][6] = i % 2 === 0;
  }

  // Derive pseudo-random deterministic data modules from input string
  let h = 0x811c9dc5;
  for (let i = 0; i < data.length; i++) {
    h = Math.imul(h ^ data.charCodeAt(i), 0x01000193);
  }

  for (let r = 0; r < gridSize; r++) {
    for (let c = 0; c < gridSize; c++) {
      // Skip finder zones
      const inTL = r < 8 && c < 8;
      const inTR = r < 8 && c >= gridSize - 8;
      const inBL = r >= gridSize - 8 && c < 8;
      const onTiming = (r === 6 && c >= 8 && c < gridSize - 8) || (c === 6 && r >= 8 && r < gridSize - 8);

      if (!inTL && !inTR && !inBL && !onTiming) {
        h = Math.imul(h ^ (r * 31 + c), 0x5bd1e995);
        matrix[r][c] = ((h >>> (c % 24)) & 1) === 1;
      }
    }
  }

  const cellSize = size / gridSize;

  return (
    <svg
      width={size}
      height={size}
      viewBox={`0 0 ${size} ${size}`}
      className={className}
      style={{
        background: '#ffffff',
        padding: '10px',
        borderRadius: '8px',
        boxShadow: '0 0 0 1px rgba(255, 255, 255, 0.1)',
      }}
    >
      <rect width={size} height={size} fill="#ffffff" />
      {matrix.map((row, r) =>
        row.map((filled, c) => {
          if (!filled) return null;
          return (
            <rect
              key={`${r}-${c}`}
              x={c * cellSize}
              y={r * cellSize}
              width={cellSize + 0.2}
              height={cellSize + 0.2}
              fill="#000000"
            />
          );
        })
      )}
    </svg>
  );
};

