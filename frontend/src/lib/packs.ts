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

/** A pack's measured trade-offs, one line each, so cards compare row by row. */
export function packFacts(p: Measured, photos: number): [label: string, value: string][] {
  return [
    ['Finds', p.findsPct >= 100 ? 'The most' : `${100 - p.findsPct}% less than Best`],
    ['Speed', `${p.photosPerMin} photos a minute`],
    ['Memory', `Up to ${p.peakGb.toFixed(1)} GB`],
    ...(photos > 0 ? [['Your photos', indexTime(photos, p.photosPerMin)] as [string, string]] : []),
  ]
}

/** Whether indexing with this pack would crowd out other apps: it takes more than three tenths of the memory. */
export const isHeavy = (p: Measured, memoryBytes: number) => p.peakGb * 1e9 > memoryBytes * 0.3
