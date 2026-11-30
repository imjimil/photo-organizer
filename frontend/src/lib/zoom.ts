export const ZOOM_ROWS = [84, 112, 150, 204, 280]
export const DEFAULT_ZOOM = 1
export const clampZoom = (z: number) => Math.max(0, Math.min(ZOOM_ROWS.length - 1, Math.round(z)))
