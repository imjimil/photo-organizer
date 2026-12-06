import type { ReactNode } from 'react'

/**
 * Windows 11 title bar (tall, 48px), drawn by the app so the content can extend into it: app identity on
 * the left, search in the middle (Photos, Explorer), the caption buttons on the right. Drag anywhere empty
 * to move the window; double-click to maximize.
 */
export function TitleBar({ children }: { children: ReactNode }) {
  return (
    <header className="titlebar" data-tauri-drag-region>
      <div className="titlebar-app" data-tauri-drag-region>
        <img src="/favicon.svg" alt="" width={16} height={16} draggable={false} />
        <span data-tauri-drag-region>Opal</span>
      </div>
      <div className="titlebar-search">{children}</div>
    </header>
  )
}
