/** Hue (0-360) of a #rrggbb colour, null for a grey. */
function hue(hex: string): number | null {
  const n = parseInt(hex.slice(1), 16);
  const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  const max = Math.max(r, g, b), d = max - Math.min(r, g, b);
  if (Number.isNaN(n) || d < 25) return null;
  const h = max === r ? (g - b) / d : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return (h * 60 + 360) % 360;
}

/** Alert colours that cannot be mistaken for the main colour: red, or orange when the main colour is itself a red. */
export function alertColors(primary: string): { danger: string; warn: string } {
  const h = hue(primary);
  const nearRed = h !== null && (h < 18 || h > 325);
  return { danger: nearRed ? "#ff7a1f" : "#ef4444", warn: "#f2c230" };
}
