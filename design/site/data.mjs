// The live demo's data: node design/site/data.mjs <photos folder> <work folder of site_demo> <out folder> (docs/website.md)
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
const [, , folder, work, out] = process.argv
const here = new URL('.', import.meta.url).pathname
const d = JSON.parse(readFileSync(`${work}/demo.json`)), plan = new Map(JSON.parse(readFileSync(`${here}plan.json`)).map((p) => [p.file, p]))
for (const f of ['photos', 'thumbs']) mkdirSync(`${out}/${f}`, { recursive: true })
const round = (n) => Math.round(n * 1e4) / 1e4
const size = (f) => execFileSync('sips', ['-g', 'pixelWidth', '-g', 'pixelHeight', f], { encoding: 'utf8' }).match(/\d+$/gm).map(Number)
const photos = d.photos.map((p) => {
  const q = plan.get(p.file)
  execFileSync('sips', ['-s', 'format', 'jpeg', '-s', 'formatOptions', '42', '-Z', '1400', `${folder}/${p.file}`, '--out', `${out}/photos/${p.id}.jpg`], { stdio: 'ignore' })
  copyFileSync(p.thumb, `${out}/thumbs/${p.id}.jpg`)
  return { id: p.id, name: q.name, taken: p.taken, city: p.city, at: p.at, favorite: q.favorite, width: p.width, height: p.height, size: p.size, thumb: size(p.thumb), text: p.text, similar: p.similar,
    lines: p.lines.map((l) => ({ text: l.text, x: round(l.x), y: round(l.y), w: round(l.w), h: round(l.h) })) }
})
const top = (q, n) => d.searches[q].hits.slice(0, n).map((h) => h[0])
const pets = top('pets', 99)
const albums = [
  { name: 'Quotes to keep', ids: photos.filter((p) => p.text.length > 60).map((p) => p.id) },
  { name: 'By the sea', ids: top('beach', 14) },
  { name: 'Good boys', ids: pets },
]
writeFileSync(`${out}/data.json`, JSON.stringify({ photos, chapters: d.chapters, memories: d.memories, themes: d.themes.map((t) => ({ title: t.title, ids: t.ids })), places: d.places, kinds: d.kinds, pets, albums, searches: d.searches }))
