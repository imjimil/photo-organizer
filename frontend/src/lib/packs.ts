type Measured = { name: string; findsPct: number; photosPerMin: number; peakGb: number }

/** How long looking at `photos` photos takes at `perMin`, as a person would say it. */
export function indexTime(photos: number, perMin: number): string {
  const min = Math.round(photos / Math.max(perMin, 1))
  if (min < 1) return 'under a minute'
  if (min < 60) return `about ${min} minute${min === 1 ? '' : 's'}`
  const h = Math.floor(min / 60)
  const m = Math.round((min % 60) / 10) * 10
  if (h >= 4 || m === 0 || m === 60) return `about ${m === 60 ? h + 1 : h} hour${h === 1 && m !== 60 ? '' : 's'}`
  return `about ${h} hour${h === 1 ? '' : 's'} ${m} minutes`
}

/** A pack's measured trade-offs in plain lines: how much it finds, how long your library takes, its memory. */
export function packFacts(p: Measured, photos: number): string[] {
  return [
    p.findsPct >= 100 ? 'The most matches' : `About ${p.findsPct}% of Best's matches`,
    photos > 0 ? `Your ${photos.toLocaleString('en-US')} photos in ${indexTime(photos, p.photosPerMin)}` : `About ${p.photosPerMin} photos a minute`,
    `Up to ${p.peakGb.toFixed(1)} GB of memory`,
  ]
}
