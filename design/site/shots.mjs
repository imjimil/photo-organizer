// Every picture of Opal on the website and in the stores, taken from the live demo (docs/website.md):
// node design/site/shots.mjs <chrome-headless-shell> <address of the site's opal/ folder> <that folder> [only: site|film|store]
import { execFileSync } from 'node:child_process'
import { mkdirSync, rmSync } from 'node:fs'
import puppeteer from 'puppeteer-core'
const [, , chrome, base, site, only] = process.argv
const store = new URL('../store', import.meta.url).pathname
const UA = { mac: 'Macintosh; Intel Mac OS X 10_15_7', win: 'Windows NT 10.0; Win64; x64' }
const wait = (ms) => new Promise((r) => setTimeout(r, ms))
const browser = await puppeteer.launch({ executablePath: chrome })

/** A page with the app in a window of `w` × `h` (without `lights` where the website draws a Mac window's own); with `say`, the store's headline above it. */
async function stage({ lights = true, plat, w, h, page: [pw, ph] = [w, h], dpr = 2, say, pill, dark }) {
  const page = await browser.newPage()
  await page.setUserAgent({ userAgent: `Mozilla/5.0 (${UA[plat]}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Safari/537.36` })
  await page.setViewport({ width: pw, height: ph, deviceScaleFactor: dpr })
  await page.goto(base + 'terms/')
  const k = pw / 1440
  await page.setContent(`<style>
    body { margin: 0; height: 100vh; overflow: hidden; text-align: center; background: ${dark ? '#15171c' : '#eef1f5'}; color: ${dark ? '#eef1f5' : '#15171c'}; font-family: ${plat === 'win' ? "'Segoe UI Variable Display', 'Segoe UI', " : ''}-apple-system, BlinkMacSystemFont, system-ui, sans-serif }
    h1 { margin: ${52 * k}px 0 ${18 * k}px; font-weight: 700; line-height: 1.1; font-size: ${62 * k}px; letter-spacing: -.045em }
    p { display: inline-flex; align-items: center; gap: ${10 * k}px; margin: 0 0 ${34 * k}px; padding: ${9 * k}px ${22 * k}px ${9 * k}px ${17 * k}px; border-radius: 99px; font-size: ${20 * k}px; background: ${dark ? '#262a33' : '#fff'}; box-shadow: 0 0 0 1px rgba(21,23,28,.08), 0 8px 24px -12px rgba(31,52,84,.35) }
    p svg { width: ${18 * k}px; opacity: .6 }
    div { position: relative; width: ${w}px; height: ${h}px; margin: 0 auto; overflow: hidden; background: #fff; ${say ? `border-radius: 14px; box-shadow: 0 0 0 1px rgba(21,23,28,${dark ? 0.6 : 0.1}), 0 30px 90px -20px rgba(${dark ? '0,0,0,.7' : '31,52,84,.35'})` : ''} }
    iframe { border: 0; width: 100%; height: 100%; display: block }
    i { position: absolute; top: 20px; width: 12px; height: 12px; border-radius: 50% }
  </style>${say ? `<h1>${say}</h1>${pill ? `<p><svg viewBox="0 0 20 20"><circle cx="8.5" cy="8.5" r="5.75" fill="none" stroke="currentColor" stroke-width="2"/><path d="m13 13 4.5 4.5" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg>${pill}</p>` : ''}` : ''}
  <div><iframe></iframe>${plat === 'mac' && lights ? '<i style="left:20px;background:#ff5f57"></i><i style="left:40px;background:#febc2e"></i><i style="left:60px;background:#28c840"></i>' : ''}</div>`)
  await page.evaluate((src) => new Promise((ok) => { addEventListener('message', (e) => e.data === 'ready' && ok()); document.querySelector('iframe').src = src }), base + 'demo/')
  const frame = () => page.frames().find((f) => f.url().includes('/demo/'))
  const ask = async (wish) => {
    await page.evaluate((x) => document.querySelector('iframe').contentWindow.postMessage(x, location.origin), wish)
    await wait(1600 + (wish.search?.length ?? 0) * 45 + (wish.open === undefined ? 0 : 1500))
    // Those on screen; pictures below the fold may never load.
    await frame().waitForFunction(() => [...document.images].every((i) => i.complete || i.getBoundingClientRect().top > innerHeight), { timeout: 8000 }).catch(() => {})
    await wait(500)
  }
  if (dark) await ask({ theme: 'dark' })
  return { page, ask }
}
async function shot(o, wish, path) {
  const { page, ask } = await stage(o)
  await ask(wish)
  await page.screenshot({ path, ...(path.endsWith('.jpg') && { type: 'jpeg', quality: 82 }) })
  await page.close()
}

const FEELING = 'feeling tiny under a huge sky', WORDS = '"miles to go"'
if (!only || only === 'site') {
  const img = (n) => `${site}/img/${n}.jpg`
  for (const [plat, end] of [['mac', ''], ['win', '-win']]) {
    await shot({ lights: false, plat, w: 1180, h: 738 }, { show: 'library' }, img(`hero${end}`))
    await shot({ lights: false, plat, w: 980, h: 613 }, { show: 'library' }, img(`tour${end}`))
    await shot({ lights: false, plat, w: 1180, h: 738 }, { show: 'years' }, img(`shelf${end}`))
    await shot({ plat, w: 1180, h: 738 }, { show: 'months' }, img(plat === 'mac' ? 'mac' : 'windows'))
  }
  const small = { plat: 'mac', w: 760, h: 760 }
  for (const [n, wish] of Object.entries({ feeling: { search: 'feeling lonely' }, moment: { search: 'coffee and a book' }, things: { search: 'old cars' }, words: { search: WORDS, open: 0 }, when: { search: 'new york 2025' }, months: { show: 'months' }, places: { show: 'places' } })) await shot(small, wish, img(n))
  await shot({ plat: 'mac', w: 1020, h: 560, page: [1200, 630], say: 'Find a photo by how it felt.' }, { search: FEELING }, img('share'))
}
if (!only || only === 'film') {
  const { page, ask } = await stage({ plat: 'mac', w: 760, h: 818, dpr: 1.5 })
  const all = [FEELING, 'golden light just before it disappears', 'feeling lonely', 'the sea when you need to think']
  for (const search of all) await ask({ search }) // every photo is in the cache before filming
  await ask({ show: 'library' })
  await page.screenshot({ path: `${site}/img/phone.jpg`, type: 'jpeg', quality: 80 })
  const rec = await page.screencast({ path: '/tmp/opal-film.webm', quality: 16, fps: 30 })
  await wait(700)
  for (const search of all) {
    await ask({ search })
    await wait(1300)
  }
  await rec.stop()
  mkdirSync(`${site}/video`, { recursive: true })
  execFileSync('ffmpeg', ['-v', 'error', '-y', '-i', '/tmp/opal-film.webm', '-vf', 'scale=1140:-2', '-c:v', 'libx264', '-crf', '25', '-preset', 'slow', '-pix_fmt', 'yuv420p', '-movflags', '+faststart', '-an', `${site}/video/phone.mp4`])
  rmSync('/tmp/opal-film.webm')
}
if (!only || only === 'store')
  for (const [plat, dir, pc, o] of [['mac', 'mac', 'Mac', { w: 1180, h: 738, page: [1440, 900] }], ['win', 'windows', 'PC', { w: 1300, h: 735, page: [1600, 900], dpr: 2.4 }]]) {
    const one = (name, say, wish, extra = {}) => shot({ plat, ...o, say, pill: wish.search, ...extra }, wish, `${store}/${dir}/${name}.png`)
    await one('1-feeling', 'Find a photo by how it felt.', { search: FEELING })
    await one('2-words', 'Find the line you remember.', { search: WORDS, open: 0 })
    await one('3-plain', 'Ask the way you would say it.', { search: 'new york 2025' })
    await one('4-dark', `Nothing leaves your ${pc}.`, { search: 'the sea when you need to think' }, { dark: true })
    await one('5-years', 'A calm home for every photo.', { show: 'years' })
    await one('6-places', 'See everywhere you have been.', { show: 'places' })
  }
await browser.close()
