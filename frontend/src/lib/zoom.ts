/** Row heights at the five sizes; the slider rests anywhere between them. */
export const ZOOM_ROWS = [84, 112, 150, 204, 280]
export const DEFAULT_ZOOM = 2
export const clampZoom = (z: number) => Math.max(0, Math.min(ZOOM_ROWS.length - 1, z))

export function rowHeightOf(zoom: number): number {
  const z = clampZoom(zoom)
  const i = Math.min(ZOOM_ROWS.length - 2, Math.floor(z))
  return ZOOM_ROWS[i] + (ZOOM_ROWS[i + 1] - ZOOM_ROWS[i]) * (z - i)
}

/** The next size up or down (⌘+ and ⌘−). */
export const stepZoom = (z: number, by: 1 | -1) => clampZoom(by > 0 ? Math.floor(z) + 1 : Math.ceil(z) - 1)
