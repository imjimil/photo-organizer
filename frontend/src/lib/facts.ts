import type { Facts } from '../api'

/** "FUJIFILM X100V"; the make is dropped when the model already starts with it ("Canon EOS R5"). */
export function cameraLine(f: Facts): string | null {
  const [make, model] = [f.make?.trim(), f.model?.trim()]
  if (!make) return model || null
  if (!model) return make
  return model.toLowerCase().startsWith(make.toLowerCase()) ? model : `${make} ${model}`
}

/** "ƒ/1.8 · 1/250 s · ISO 160 · 23 mm", leaving out what the file doesn't say. */
export function exposureLine(f: Facts): string | null {
  const parts = [f.fNumber && `ƒ/${f.fNumber}`, f.exposure && `${f.exposure} s`, f.iso && `ISO ${f.iso}`, f.focalMm && `${f.focalMm} mm`].filter(Boolean)
  return parts.length ? parts.join(' · ') : null
}

/** "33.8599° S, 151.2085° E". */
export function placeLine(f: Facts): string | null {
  if (f.lat == null || f.lon == null) return null
  return `${Math.abs(f.lat).toFixed(4)}° ${f.lat < 0 ? 'S' : 'N'}, ${Math.abs(f.lon).toFixed(4)}° ${f.lon < 0 ? 'W' : 'E'}`
}

/** "0:07", "1:15", "1:02:05"; rounds up so a short clip never reads "0:00". */
export function durationLabel(ms: number | null | undefined): string {
  if (ms == null) return ''
  const t = Math.max(1, Math.round(ms / 1000))
  const [h, m, s] = [Math.floor(t / 3600), Math.floor((t % 3600) / 60), t % 60]
  const ss = String(s).padStart(2, '0')
  return h ? `${h}:${String(m).padStart(2, '0')}:${ss}` : `${m}:${ss}`
}
