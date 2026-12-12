/** `[light, contrast, color, warmth]`, each −1 to 1; all 0 is the photo as taken. */
export type Adjust = [number, number, number, number]

export const NONE: Adjust = [0, 0, 0, 0]
const LUMA = [0.2126, 0.7152, 0.0722]

const toLinear = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)
const toSrgb = (l: number) => (l <= 0.0031308 ? l * 12.92 : 1.055 * l ** (1 / 2.4) - 0.055)

/**
 * Channel `c` (0 red, 1 green, 2 blue) of `v` (0–1) after light (±1.5 stops) and warmth in linear light, then
 * contrast around middle grey. The same math as `opal_core::library::adjust`, which makes the saved copies.
 */
export function curve(v: number, c: number, a: Adjust): number {
  const [light, contrast, , warmth] = a
  const tint = c === 0 ? 1 + 0.15 * warmth : c === 2 ? 1 - 0.15 * warmth : 1
  const s = toSrgb(Math.min(toLinear(v) * 2 ** (1.5 * light) * tint, 1))
  return Math.min(1, Math.max(0, (s - 0.5) * (1 + 0.6 * contrast) + 0.5))
}

/** Row-major 3×3 saturation matrix: `color` −1 is grey, 1 twice as colorful. */
export function saturation(color: number): number[] {
  const s = 1 + color
  return [0, 1, 2].flatMap((row) => [0, 1, 2].map((col) => LUMA[col] * (1 - s) + (row === col ? s : 0)))
}

/** What an SVG filter needs (in sRGB): a 256-step table per channel, then a 4×5 color matrix. */
export function filterValues(a: Adjust): { tables: [string, string, string]; matrix: string } {
  const table = (c: number) => Array.from({ length: 256 }, (_, v) => curve(v / 255, c, a).toFixed(4)).join(' ')
  const m = saturation(a[2])
  const matrix = [...m.slice(0, 3), 0, 0, ...m.slice(3, 6), 0, 0, ...m.slice(6, 9), 0, 0, 0, 0, 0, 1, 0].map((x) => +x.toFixed(6)).join(' ')
  return { tables: [table(0), table(1), table(2)], matrix }
}

export const isNone = (a: Adjust) => a.every((v) => v === 0)

/** Ready-made looks: each only sets the four sliders, so it previews, saves and exports like any adjustment. */
export const LOOKS: [string, Adjust][] = [
  ['Original', NONE],
  ['Vivid', [0.04, 0.2, 0.35, 0.04]],
  ['Warm', [0.04, 0.04, 0.1, 0.45]],
  ['Cool', [0, 0.06, 0, -0.4]],
  ['Dramatic', [-0.16, 0.5, -0.12, 0]],
  ['Soft', [0.12, -0.35, -0.15, 0.08]],
  ['Mono', [0, 0.18, -1, 0]],
  ['Noir', [-0.12, 0.6, -1, 0]],
]

export const sameAdjust = (a: Adjust, b: Adjust) => a.every((v, i) => Math.abs(v - b[i]) < 0.005)
