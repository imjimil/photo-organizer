import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { api, isMac, type Card, type IndexStatus, type Overview, type SearchResult, type Source } from './api'
import { Grid } from './components/Grid'
import { Sidebar } from './components/Sidebar'
import { Viewer } from './components/Viewer'

const PAGE = 300
const IDLE: IndexStatus = { running: false, phase: 'idle', done: 0, total: 0, error: null }

/** Words worth highlighting in the viewer: quoted phrases, +words, and plain words (not operators). */
function termsOf(query: string, exact: string[]): string[] {
  const plain = query
    .replace(/["“”][^"“”]*["“”]?/g, ' ')
    .split(/\s+/)
    .filter((w) => w && !/^[-+]?\w+:/.test(w) && !w.startsWith('-'))
    .map((w) => w.replace(/^\+/, '').replace(/[^\p{L}\p{N}']/gu, ''))
  return [...exact, ...plain].filter((t) => t.length >= 3)
}

export default function App() {
  const [query, setQuery] = useState('')
  const [lastResult, setResult] = useState<SearchResult | null>(null)
  const [pending, setBusy] = useState(false)
  const [library, setLibrary] = useState<Card[]>([])
  const [libraryDone, setLibraryDone] = useState(false)
  const [sources, setSources] = useState<Source[] | null>(null)
  const [overview, setOverview] = useState<Overview | null>(null)
  const [status, setStatus] = useState<IndexStatus>(IDLE)
  const [viewer, setViewer] = useState<{ index: number; origin: DOMRect } | null>(null)
  const [toastMsg, setToastMsg] = useState<string | null>(null)
  const [lastError, setError] = useState<string | null>(null)
  const input = useRef<HTMLInputElement>(null)
  const scroller = useRef<HTMLDivElement>(null)
  const loading = useRef(false)
  const seq = useRef(0)

  const toast = useCallback((msg: string) => {
    setToastMsg(msg)
    window.setTimeout(() => setToastMsg((m) => (m === msg ? null : m)), 1800)
  }, [])

  const refresh = useCallback(async () => {
    const [s, o] = await Promise.all([api.sources(), api.overview()])
    setSources(s)
    setOverview(o)
    setStatus(o.status)
  }, [])

  const loadMore = useCallback(async (reset = false) => {
    if (loading.current) return
    loading.current = true
    try {
      const offset = reset ? 0 : library.length
      const page = await api.library(offset, PAGE)
      setLibrary((l) => (reset ? page : [...l, ...page]))
      setLibraryDone(page.length < PAGE)
    } finally {
      loading.current = false
    }
  }, [library.length])

  // Launch: load state, then pick up any new screenshots in the background.
  useEffect(() => {
    // Both only set state after awaiting the backend.
    // eslint-disable-next-line react-hooks/set-state-in-effect
    refresh().then(() => api.startIndex())
    loadMore(true)
    return api.onIndexStatus((s) => {
      setStatus(s)
      if (!s.running) {
        refresh()
        loadMore(true)
      }
    })
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  // While indexing, refresh the library now and then so new images appear.
  useEffect(() => {
    if (!status.running) return
    const t = window.setInterval(() => {
      api.overview().then(setOverview)
      if (!query.trim()) loadMore(true)
    }, 8000)
    return () => window.clearInterval(t)
  }, [status.running, query, loadMore])

  // Search as you type, newest query wins.
  useEffect(() => {
    const q = query.trim()
    const id = ++seq.current
    if (!q) return
    const t = window.setTimeout(async () => {
      setBusy(true)
      try {
        const r = await api.search(q, 200)
        if (id !== seq.current) return
        setResult(r)
        setError(null)
        scroller.current?.scrollTo({ top: 0 })
      } catch (e) {
        if (id === seq.current) setError(String(e))
      } finally {
        if (id === seq.current) setBusy(false)
      }
    }, 280)
    return () => window.clearTimeout(t)
  }, [query])

  // ⌘K / Ctrl+K or "/" focuses search from anywhere.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const typing = document.activeElement instanceof HTMLInputElement
      if (((e.metaKey || e.ctrlKey) && e.key === 'k') || (e.key === '/' && !typing && !viewer)) {
        e.preventDefault()
        input.current?.focus()
        input.current?.select()
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [viewer])

  // An empty query shows the library; stale results/errors from the last query are ignored.
  const searching = query.trim() !== ''
  const result = searching ? lastResult : null
  const error = searching ? lastError : null
  const busy = searching && pending
  const cards = result ? result.cards : library
  const terms = useMemo(() => termsOf(query, result?.exact ?? []), [query, result])

  const addFolder = async () => {
    const path = await api.pickFolder()
    if (!path) return
    try {
      await api.addSource(path)
      await refresh()
      toast('Folder added')
    } catch (e) {
      toast(String(e))
    }
  }

  const removeFolder = async (s: Source) => {
    await api.removeSource(s.id)
    await refresh()
    loadMore(true)
    toast(`${s.name} removed`)
  }

  const noSources = sources !== null && sources.length === 0
  const shortcut = isMac ? '⌘K' : 'Ctrl K'

  return (
    <div className="app">
      <Sidebar
        sources={sources ?? []}
        total={overview?.images ?? 0}
        status={status}
        libraryActive={!result}
        onLibrary={() => {
          setQuery('')
          scroller.current?.scrollTo({ top: 0, behavior: 'smooth' })
        }}
        onAdd={addFolder}
        onRemove={removeFolder}
      />

      <main className="content">
        <div className="top" data-tauri-drag-region>
          <div className={busy ? 'search busy' : 'search'}>
            <input
              ref={input}
              autoFocus
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              onKeyDown={(e) => e.key === 'Escape' && setQuery('')}
              placeholder="A feeling, a moment, or “exact words”"
              aria-label="Search your quotes"
              spellCheck={false}
              disabled={noSources}
            />
            <div className="search-line">
              <div />
            </div>
          </div>
          <div className="meta" data-tauri-drag-region>
            {result ? (
              <span>{result.cards.length === 0 ? 'Nothing matched' : `${result.cards.length.toLocaleString()} ${result.cards.length === 1 ? 'quote' : 'quotes'}`}</span>
            ) : overview && overview.images > 0 ? (
              <span>Most recent first</span>
            ) : null}
            {!noSources && (
              <span className="hint">
                <kbd>{shortcut}</kbd> to search
              </span>
            )}
          </div>
        </div>

        <div ref={scroller} className={busy && result ? 'scroller swapping' : 'scroller'}>
          {noSources ? (
            <div className="empty">
              <h2>Start with the folder where your quotes live</h2>
              <p>
                Opal reads the words in every image and learns what they mean, so you can find them by feeling, by moment, or by exact words.
                Everything stays on this computer.
              </p>
              <button className="button" onClick={addFolder}>
                Add folder
              </button>
            </div>
          ) : error ? (
            <div className="empty">
              <h2>Search isn’t ready</h2>
              <p>{error}</p>
            </div>
          ) : result && result.cards.length === 0 ? (
            <div className="empty">
              <h2>Nothing matched “{query.trim()}”</h2>
              <p>
                Try describing the feeling in other words, or put the exact words you remember in quotes, like <code>"the grief stays"</code>.
                {status.running && ' Some images are still being indexed.'}
              </p>
            </div>
          ) : (
            <Grid
              cards={cards}
              scroller={scroller}
              hiddenId={viewer ? cards[viewer.index]?.id ?? null : null}
              onOpen={(index, el) => setViewer({ index, origin: el.getBoundingClientRect() })}
              onEnd={!result && !libraryDone ? () => void loadMore() : undefined}
            />
          )}
        </div>
      </main>

      {viewer && cards[viewer.index] && (
        <Viewer
          cards={cards}
          index={viewer.index}
          origin={viewer.origin}
          terms={terms}
          onIndex={(index) => setViewer((v) => v && { ...v, index })}
          onClosed={() => setViewer(null)}
          toast={toast}
        />
      )}

      <div className={toastMsg ? 'toast show' : 'toast'} role="status">
        {toastMsg}
      </div>
    </div>
  )
}
