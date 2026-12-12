import { useEffect, useState, type ReactNode } from 'react'
import { api, type Card, type ExportOptions } from '../api'
import { aboutSize, exportLabel, QUALITIES, readExportOptions, SIZES } from '../lib/exporting'
import { Sheet } from './Sheet'

const OPTIONS_KEY = 'opal.export'
const DIR_KEY = 'opal.exportDir'

export function Segmented<T>({ label, value, choices, onChange }: { label: string; value: T; choices: readonly (readonly [T, string])[]; onChange: (v: T) => void }) {
  return (
    <div className="segmented" role="group" aria-label={label}>
      {choices.map(([v, text]) => (
        <button key={text} aria-pressed={v === value} onClick={() => onChange(v)}>
          {text}
        </button>
      ))}
    </div>
  )
}

export function Row({ title, detail, children }: { title: string; detail?: ReactNode; children: ReactNode }) {
  return (
    <div className="list-row">
      <div className="main">
        <div>{title}</div>
        {detail && <div className="detail">{detail}</div>}
      </div>
      {children}
    </div>
  )
}

export function Switch({ label, detail, checked, onChange }: { label: string; detail?: string; checked: boolean; onChange: (on: boolean) => void }) {
  return (
    <Row title={label} detail={detail}>
      <input type="checkbox" role="switch" className="switch" aria-label={label} checked={checked} onChange={(e) => onChange(e.target.checked)} />
    </Row>
  )
}

/** Export: format, size, names and what goes along, then where. See DESIGN.md, Export. */
export function ExportSheet({ cards, onClose, onExport }: { cards: Card[]; onClose: () => void; onExport: (options: ExportOptions, dest: string) => void }) {
  const [o, setO] = useState(() => readExportOptions(localStorage.getItem(OPTIONS_KEY)))
  const [dest, setDest] = useState<string | null>(() => localStorage.getItem(DIR_KEY))
  const [estimate, setEstimate] = useState<number | null>(null)
  const set = (patch: Partial<ExportOptions>) => setO((x) => ({ ...x, ...patch }))
  const ids = cards.map((c) => c.id)
  const videos = cards.filter((c) => c.video).length
  const lives = cards.some((c) => c.live)
  const raws = cards.filter((c) => c.raw).length
  const copying = o.format === 'original'

  useEffect(() => {
    if (dest === null) api.defaultExportDir().then(setDest, () => {})
  }, [dest])
  useEffect(() => {
    let live = true
    const t = setTimeout(() => api.exportEstimate(ids, o).then((n) => live && setEstimate(n), () => live && setEstimate(null)), 150)
    return () => {
      live = false
      clearTimeout(t)
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps -- ids change only with the cards
  }, [o, cards])

  const choose = async () => {
    const picked = await api.pickFolder('Choose where to export')
    if (picked) setDest(picked)
  }
  const titled = o.naming !== 'title' || o.title.trim() !== ''
  const go = () => {
    if (!dest || !titled) return
    localStorage.setItem(OPTIONS_KEY, JSON.stringify(o))
    localStorage.setItem(DIR_KEY, dest)
    onExport(o, dest)
  }

  return (
    <Sheet
      title={exportLabel(cards.length, videos).replace(/(Photos?|Videos?|Items?)$/, (w) => w.toLowerCase())}
      onClose={onClose}
      footer={
        <>
          <span className="export-estimate" aria-live="polite">
            {estimate !== null && aboutSize(estimate)}
          </span>
          <button className="btn" onClick={onClose}>
            Cancel
          </button>
          <button className="btn primary" onClick={go} disabled={!dest || !titled}>
            {exportLabel(cards.length, videos)}
          </button>
        </>
      }
    >
      <div
        className="export-sheet"
        onKeyDown={(e) => {
          if (e.key === 'Enter' && !(e.target instanceof HTMLButtonElement)) go()
        }}
      >
        <section>
          <div className="list">
            <Row title="Format">
              <Segmented label="Format" value={o.format} choices={[['original', 'Original'], ['jpeg', 'JPEG'], ['png', 'PNG']] as const} onChange={(format) => set({ format })} />
            </Row>
            {o.format === 'jpeg' && (
              <Row title="Quality">
                <Segmented label="Quality" value={o.quality} choices={QUALITIES} onChange={(quality) => set({ quality })} />
              </Row>
            )}
            {!copying && (
              <Row title="Size" detail={o.longEdge ? `${o.longEdge.toLocaleString()} pixels on the long side, never larger than the photo` : 'As large as the photo'}>
                <Segmented label="Size" value={o.longEdge} choices={SIZES} onChange={(longEdge) => set({ longEdge })} />
              </Row>
            )}
            <Row title="File names">
              <Segmented label="File names" value={o.naming} choices={[['original', 'Original'], ['date', 'Date Taken'], ['title', 'Title']] as const} onChange={(naming) => set({ naming })} />
            </Row>
            {o.naming === 'title' && (
              <div className="list-row">
                <input className="field" autoFocus placeholder="Title, such as Summer in Lisbon" aria-label="Title" value={o.title} onChange={(e) => set({ title: e.target.value })} />
              </div>
            )}
          </div>
        </section>
        <section>
          {copying ? (
            <>
              <p className="muted export-note">Files are copied exactly as they are.</p>
              {raws > 0 && (
                <div className="list">
                  <Switch
                    label="Include RAW files"
                    detail={`${raws === 1 ? 'The RAW is' : `${raws.toLocaleString()} RAWs are`} saved beside ${raws === 1 ? 'its JPEG' : 'their JPEGs'}, under the same name`}
                    checked={o.raw}
                    onChange={(raw) => set({ raw })}
                  />
                </div>
              )}
            </>
          ) : (
            <div className="list">
              <Switch label="Include edits" detail="Crop, turns, and light and color" checked={o.edits} onChange={(edits) => set({ edits })} />
              <Switch label="Include location" checked={o.location} onChange={(location) => set({ location })} />
              <Switch label="Include details" detail={o.format === 'png' ? 'Date taken and camera' : 'Date taken, camera, rating, tags and note'} checked={o.metadata} onChange={(metadata) => set({ metadata })} />
              {lives && (
                <Switch
                  label="Include Live Photo motion"
                  detail={o.location ? 'Saved beside the photo, under the same name' : 'Left out without location: the motion holds the place too'}
                  checked={o.liveVideo && o.location}
                  onChange={(liveVideo) => set({ liveVideo, ...(liveVideo && { location: true }) })}
                />
              )}
            </div>
          )}
          {videos > 0 && !copying && <p className="muted export-note">{(videos === 1 ? 'The video is copied as it is' : 'Videos are copied as they are') + (o.location ? '.' : ', place included.')}</p>}
        </section>
        <section>
          <div className="list">
            <Row title="Save to" detail={<span title={dest ?? undefined}>{dest ?? '…'}</span>}>
              <button className="btn" onClick={() => void choose()}>
                Choose…
              </button>
            </Row>
          </div>
        </section>
      </div>
    </Sheet>
  )
}
