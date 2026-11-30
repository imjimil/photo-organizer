import { Icon } from './Icon'

/** First run: one clear action, plus drag & drop. */
export function Welcome({ dropping, onAdd }: { dropping: boolean; onAdd: () => void }) {
  return (
    <div className="center">
      <div className={dropping ? 'welcome drop' : 'welcome'}>
        <div className="glyph">
          <Icon name="quote" />
        </div>
        <h2>Add your quotes folder</h2>
        <p>Opal reads the words in every image and learns what they mean, so you can find them by feeling, by moment, or by exact words. Everything stays on this computer.</p>
        <button className="btn primary large" onClick={onAdd}>
          Add Folder…
        </button>
        <p className="or">or drop a folder here</p>
      </div>
    </div>
  )
}
