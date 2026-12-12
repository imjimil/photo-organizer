import { api, isMac } from '../api'
import { Row } from './ExportSheet'
import { Sheet } from './Sheet'

/**
 * Moving from Google Photos. Google lets no app read a whole library, so it goes through Takeout: ask Google for
 * the export, unzip it, add the folder. The photos stay where they're unzipped (an external drive is fine).
 */
export function GooglePhotosSheet({ onClose, onAddFolder }: { onClose: () => void; onAddFolder: () => void }) {
  const open = () => api.openTakeout().catch(() => {})
  return (
    <Sheet
      title="Move from Google Photos"
      onClose={onClose}
      footer={
        <button className="btn" onClick={onClose}>
          Done
        </button>
      }
    >
      <div className="export-sheet">
        <section>
          <div className="list">
            <Row title="1. Ask Google for your photos" detail="Google Photos is already chosen. Pick .zip, 50 GB parts.">
              <button className="btn" onClick={() => void open()}>
                Open Takeout
              </button>
            </Row>
            <Row title="2. Unzip every download into one folder" detail={`It can be on an external drive. Opal keeps only small previews on this ${isMac ? 'Mac' : 'PC'}.`}>
              {null}
            </Row>
            <Row title="3. Add that folder to Opal" detail="Later parts: unzip into the same folder.">
              <button className="btn primary" onClick={onAddFolder}>
                Choose Folder…
              </button>
            </Row>
          </div>
          <p className="muted export-note">Google can take hours or days to prepare a big library. Dates, places, favorites and descriptions come along, and Opal offers to make your Google albums here.</p>
        </section>
      </div>
    </Sheet>
  )
}
