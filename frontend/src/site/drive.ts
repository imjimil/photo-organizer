/** What the web page around the demo can ask of it. Each new wish replaces the one under way. */
export type Wish = { stop: true } | { search: string; open?: number } | { show: 'library' | 'years' | 'months' | 'collections' | 'memories' | 'places' } | { theme: 'light' | 'dark' }

const soon = (ms: number) => new Promise((r) => setTimeout(r, ms))
const find = (css: string, says?: string) => [...document.querySelectorAll<HTMLElement>(css)].find((e) => !says || e.textContent?.trim().startsWith(says))

function say(input: HTMLInputElement, value: string) {
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(input, value) // past React's own setter, as typing is
  input.dispatchEvent(new Event('input', { bubbles: true }))
}

let turn = 0
async function run(wish: Wish, warm: (query: string) => void) {
  if ('theme' in wish) return document.documentElement.setAttribute('data-theme', wish.theme)
  const mine = ++turn
  // Like a person would: close what is open, then click or type.
  if (find('.viewer-bar') && !('stop' in wish)) {
    document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))
    await soon(450)
  }
  if (mine !== turn || 'stop' in wish) return
  const input = find('.search input') as HTMLInputElement
  if ('search' in wish) {
    warm(wish.search)
    if (input.value !== wish.search) {
      if (matchMedia('(prefers-reduced-motion: reduce)').matches) say(input, wish.search)
      else {
        say(input, '')
        for (let n = 1; n <= wish.search.length; n++) {
          await soon(38)
          if (mine !== turn) return
          say(input, wish.search.slice(0, n))
        }
      }
      await soon(1100) // its results
    }
    if (mine === turn && wish.open !== undefined) document.querySelectorAll<HTMLElement>('.grid [data-id]')[wish.open]?.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }))
  } else {
    if (input.value) say(input, '')
    await soon(60)
    if (wish.show === 'collections' || wish.show === 'memories' || wish.show === 'places') {
      find('.sidebar button', 'Collections')?.click()
      if (wish.show === 'collections') return
      await soon(120)
      find('main button', wish.show === 'places' ? 'Places' : 'Memories')?.click()
    } else {
      find('.sidebar button', 'Library')?.click()
      await soon(120)
      find('main button', { library: 'All', years: 'Years', months: 'Months' }[wish.show])?.click()
    }
  }
}

/** Listens to the page it is on (the same site only), and says when it is ready and when a visitor takes over.
 *  `warm` fetches a search's photos while its words are still being typed. */
export function drive(warm: (query: string) => void) {
  if (window.parent === window) return
  addEventListener('message', (e) => e.origin === location.origin && void run(e.data as Wish, warm))
  addEventListener('pointerdown', (e) => e.isTrusted && (turn++, parent.postMessage('mine', location.origin)), true)
  const seen = setInterval(() => {
    if (!document.querySelector('.grid img')) return
    clearInterval(seen)
    parent.postMessage('ready', location.origin)
  }, 100)
}
