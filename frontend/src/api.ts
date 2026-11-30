import { convertFileSrc, invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export type Matched = 'words' | 'meaning' | 'look'

export interface Card {
  id: number
  thumb: string
  path: string
  name: string
  folder: string
  width: number
  height: number
  mtime: number
  matched: Matched[]
}

export interface SearchResult {
  cards: Card[]
  exact: string[]
  elapsedMs: number
}

export interface Detail {
  card: Card
  text: string
  source: string
  size: number
  copies: string[]
}

export interface Source {
  id: string
  name: string
  path: string
  online: boolean
  lastScanAt: number | null
}

export interface IndexStatus {
  running: boolean
  phase: 'idle' | 'scanning' | 'reading' | 'understanding' | 'looking'
  done: number
  total: number
  error: string | null
}

export interface Overview {
  status: IndexStatus
  images: number
  read: number
  understood: number
  seen: number
  failed: number
}

export interface Api {
  library(offset: number, limit: number): Promise<Card[]>
  search(query: string, limit: number): Promise<SearchResult>
  imageDetail(id: number): Promise<Detail>
  sources(): Promise<Source[]>
  addSource(path: string): Promise<void>
  removeSource(id: string): Promise<void>
  overview(): Promise<Overview>
  startIndex(): Promise<void>
  cancelIndex(): Promise<void>
  reveal(path: string): Promise<void>
  pickFolder(): Promise<string | null>
  onIndexStatus(cb: (s: IndexStatus) => void): () => void
  src(path: string): string
}

const tauri: Api = {
  library: (offset, limit) => invoke('library', { offset, limit }),
  search: (query, limit) => invoke('search', { query, limit }),
  imageDetail: (id) => invoke('image_detail', { id }),
  sources: () => invoke('sources'),
  addSource: (path) => invoke('add_source', { path }),
  removeSource: (id) => invoke('remove_source', { id }),
  overview: () => invoke('overview'),
  startIndex: () => invoke('start_index'),
  cancelIndex: () => invoke('cancel_index'),
  reveal: (path) => invoke('reveal', { path }),
  async pickFolder() {
    const { open } = await import('@tauri-apps/plugin-dialog')
    const picked = await open({ directory: true, title: 'Choose a folder of quotes' })
    return typeof picked === 'string' ? picked : null
  },
  onIndexStatus(cb) {
    const off = listen<IndexStatus>('index-status', (e) => cb(e.payload))
    return () => void off.then((f) => f())
  },
  src: (path) => convertFileSrc(path),
}

const inTauri = '__TAURI_INTERNALS__' in window

/** Outside Tauri (browser design review) a dev-only mock stands in. */
export const api: Api = inTauri || !import.meta.env.DEV ? tauri : (await import('./dev/mock')).mock

export const isMac = navigator.userAgent.includes('Mac')
export const revealLabel = isMac ? 'Show in Finder' : 'Show in Explorer'
