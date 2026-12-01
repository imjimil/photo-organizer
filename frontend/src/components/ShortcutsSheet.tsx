import { isMac } from '../api'
import { keyLabel, SHORTCUTS } from '../lib/shortcuts'
import { Sheet } from './Sheet'

/** Every shortcut from the one shared list, grouped by where it works. */
export function ShortcutsSheet({ onClose }: { onClose: () => void }) {
  const contexts = [...new Set(SHORTCUTS.map((s) => s.context))]
  return (
    <Sheet title="Keyboard Shortcuts" onClose={onClose}>
      {contexts.map((c) => (
        <section key={c}>
          <h3>{c === 'Library' ? 'Library and search' : 'Viewing a quote'}</h3>
          <dl className="shortcuts">
            {SHORTCUTS.filter((s) => s.context === c).map((s) => (
              <div key={s.keys}>
                <dt>{s.label}</dt>
                <dd>
                  <kbd>{isMac && s.macKeys ? s.macKeys : keyLabel(s.keys)}</kbd>
                </dd>
              </div>
            ))}
          </dl>
        </section>
      ))}
    </Sheet>
  )
}
