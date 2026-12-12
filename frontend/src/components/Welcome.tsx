import type { SuggestedFolder } from '../api'
import { Icon } from './Icon'

/** First run: one clear action, folders that likely hold photos, plus drag & drop. */
export function Welcome({ dropping, suggested, onAdd }: { dropping: boolean; suggested: SuggestedFolder[]; onAdd: (from?: string) => void }) {
  return (
    <div className="center">
      <div className={dropping ? 'welcome drop' : 'welcome'}>
        <img className="glyph" src="/favicon.svg" alt="" draggable={false} />
        <h2>Add your photo folders</h2>
        <p>Opal reads the words in every image and learns what they mean, so you can find them by feeling, by moment, or by exact words. Everything stays on this computer.</p>
        <button className="btn primary large" onClick={() => onAdd()}>
          Add Folder…
        </button>
        {suggested.length > 0 && (
          <div className="suggested" role="group" aria-label="Suggested folders">
            {suggested.map((f) => (
              <button key={f.path} className="suggested-folder" title={f.path} onClick={() => onAdd(f.path)}>
                <Icon name={f.cloud ? 'cloud' : 'photos'} />
                {f.name}
              </button>
            ))}
          </div>
        )}
        <p className="or">or drop a folder here</p>
      </div>
    </div>
  )
}
