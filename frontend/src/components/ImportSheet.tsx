import { useEffect, useState } from 'react'
import { api, type ImportFrom, type ImportTarget, type Survey } from '../api'
import { roomProblem, surveyLine } from '../lib/importCopy'
import { Row } from './ExportSheet'
import { Icon, type IconName } from './Icon'
import { Sheet } from './Sheet'

/** Import, before it copies: what's there, how big, what's already in the library, and where it will go. */
export function ImportSheet({ from, name, icon, onClose, onImport }: { from: ImportFrom; name: string; icon: IconName; onClose: () => void; onImport: () => void }) {
  const [target, setTarget] = useState<ImportTarget | null>(null)
  const [survey, setSurvey] = useState<Survey | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)

  // Each look (the first, Try Again, a new folder) asks again.
  const [attempt, setAttempt] = useState(0)
  useEffect(() => {
    let live = true
    api.importTarget().then((t) => live && setTarget(t), (e) => live && setError(String(e)))
    api.surveyImport(from).then((s) => live && setSurvey(s), (e) => live && setError(String(e)))
    return () => {
      live = false
    }
  }, [from, attempt])
  const look = () => {
    setSurvey(null)
    setError(null)
    setAttempt((n) => n + 1)
  }

  const change = async () => {
    const picked = await api.pickFolder('Choose where imports go')
    if (!picked) return
    try {
      setTarget(await api.setImportTarget(picked))
      look() // the free space is the new folder's disk's
    } catch (e) {
      setError(String(e))
    }
  }

  const room = survey && roomProblem(survey)
  const nothingNew = survey !== null && survey.already !== null && survey.already >= survey.count
  const go = async () => {
    if (!target || !survey || room || nothingNew || busy) return
    setBusy(true)
    try {
      // The first import makes the suggested folder (and adds it to the library).
      if (!target.chosen) setTarget(await api.setImportTarget(target.path))
      onImport()
    } catch (e) {
      setError(String(e))
      setBusy(false)
    }
  }

  const offline = target && !target.online
  return (
    <Sheet
      title={`Import from ${name}`}
      onClose={onClose}
      footer={
        <>
          <button className="btn" onClick={onClose}>
            Cancel
          </button>
          <button className="btn primary" onClick={() => void go()} disabled={!target || !survey || !!room || nothingNew || !!offline || busy}>
            {nothingNew ? 'Nothing New' : 'Import'}
          </button>
        </>
      }
    >
      <div className="export-sheet import-sheet">
        <section className="import-what" aria-live="polite">
          <Icon name={icon} />
          {error ? (
            <div>
              <p className="import-error">{error}</p>
              <button className="btn" onClick={look}>
                Try Again
              </button>
            </div>
          ) : survey ? (
            <p>{surveyLine(survey)}</p>
          ) : (
            <p className="muted">
              <span className="spinner" aria-hidden="true" />
              {from.kind === 'phone' ? `Looking at ${name}… If it asks, unlock it and tap Trust.` : `Looking at ${name}…`}
            </p>
          )}
        </section>
        {room && <p className="import-error">{room} Free up space, or choose a folder on another disk.</p>}
        <section>
          <div className="list">
            <Row title="Copy to" detail={target && <span title={target.path}>{offline ? `${target.label} isn’t connected` : target.label}</span>}>
              <button className="btn" onClick={() => void change()}>
                Change…
              </button>
            </Row>
          </div>
          <p className="muted export-note">{from.kind === 'photos' ? 'Originals stay in Photos. Favorites and albums come along.' : `Originals stay on ${name}. Photos are filed by the day they were taken.`}</p>
        </section>
      </div>
    </Sheet>
  )
}
