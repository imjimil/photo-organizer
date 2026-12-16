import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { Icon, type IconName } from './Icon'

export type MenuEntry =
  | { label: string; icon?: IconName; shortcut?: string; disabled?: boolean; danger?: boolean; run: () => void }
  | { label: string; icon?: IconName; submenu: MenuEntry[] }
  | 'separator'

interface Props {
  x: number
  y: number
  entries: MenuEntry[]
  onClose: () => void
}

/** Native-feeling context/popup menu: keyboard navigable, closes on outside click or Escape. */
export function Menu({ x, y, entries, onClose }: Props) {
  const ref = useRef<HTMLDivElement>(null)
  const [pos, setPos] = useState({ x, y })
  const [active, setActive] = useState(-1)
  const [sub, setSub] = useState<{ index: number; x: number; y: number } | null>(null)
  const items = entries.map((e, i) => ({ e, i })).filter(({ e }) => e !== 'separator')
  // When any row has an icon, rows without one keep its slot so labels line up (checkmark menus).
  const indent = entries.some((e) => e !== 'separator' && e.icon)

  useLayoutEffect(() => {
    const r = ref.current!.getBoundingClientRect()
    setPos({ x: Math.min(x, window.innerWidth - r.width - 8), y: Math.min(y, window.innerHeight - r.height - 8) })
  }, [x, y])

  useEffect(() => {
    // A closed menu still on screen while it fades out (Exit) takes no clicks or keys.
    const gone = () => !!ref.current?.closest('.leaving')
    const down = (e: MouseEvent) => {
      if (!gone() && !(e.target as Element).closest('.menu')) onClose()
    }
    const key = (e: KeyboardEvent) => {
      if (sub || gone()) return
      const n = items.length
      if (e.key === 'Escape') onClose()
      else if (e.key === 'ArrowDown') setActive((a) => (a + 1) % n)
      else if (e.key === 'ArrowUp') setActive((a) => (a - 1 + n) % n)
      else if (e.key === 'Enter' && active >= 0) {
        const it = items[active].e
        if (it !== 'separator' && 'run' in it && !it.disabled) {
          onClose()
          it.run()
        }
      } else return
      e.preventDefault()
      e.stopPropagation()
    }
    window.addEventListener('mousedown', down)
    window.addEventListener('keydown', key, true)
    return () => {
      window.removeEventListener('mousedown', down)
      window.removeEventListener('keydown', key, true)
    }
  }, [items, active, onClose, sub])

  return (
    <>
      <div ref={ref} className="menu" role="menu" style={{ left: pos.x, top: pos.y }} onContextMenu={(e) => e.preventDefault()}>
        {entries.map((e, i) =>
          e === 'separator' ? (
            <hr key={i} />
          ) : (
            <MenuItem
              key={i}
              entry={e}
              indent={indent}
              selected={items[active]?.i === i || sub?.index === i}
              onHover={(el) => {
                setActive(items.findIndex((it) => it.i === i))
                if ('submenu' in e) {
                  const r = el.getBoundingClientRect()
                  setSub({ index: i, x: r.right + 2, y: r.top - 5 })
                } else setSub(null)
              }}
              onRun={() => {
                if ('run' in e && !e.disabled) {
                  onClose()
                  e.run()
                }
              }}
            />
          ),
        )}
      </div>
      {sub && (() => {
        const e = entries[sub.index]
        return e !== 'separator' && 'submenu' in e ? <Menu x={sub.x} y={sub.y} entries={e.submenu} onClose={onClose} /> : null
      })()}
    </>
  )
}

function MenuItem({
  entry,
  indent,
  selected,
  onHover,
  onRun,
}: {
  entry: Exclude<MenuEntry, 'separator'>
  indent: boolean
  selected: boolean; onHover: (el: HTMLElement) => void; onRun: () => void }) {
  const disabled = 'run' in entry && entry.disabled
  let tail: ReactNode = null
  if ('submenu' in entry) tail = <Icon name="right" className="shortcut" />
  else if (entry.shortcut) tail = <span className="shortcut">{entry.shortcut}</span>
  return (
    <button
      className="pop-item"
      role="menuitem"
      aria-selected={selected && !disabled}
      disabled={disabled}
      onMouseEnter={(e) => onHover(e.currentTarget)}
      onClick={onRun}
      style={'danger' in entry && entry.danger ? { color: selected ? undefined : '#ff3b30' } : undefined}
    >
      {entry.icon ? <Icon name={entry.icon} /> : indent && <span className="icon icon-slot" aria-hidden="true" />}
      <span>{entry.label}</span>
      {tail}
    </button>
  )
}
