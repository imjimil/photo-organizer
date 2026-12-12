import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import App from './App'
import { ErrorBoundary } from './components/ErrorBoundary'
import { api, isMac } from './api'
import { loadSymbols } from './lib/symbols'
import './styles/tokens.css'
import './styles/app.css'
import './styles/viewer.css'
import './styles/windows.css'

if (!('__TAURI_INTERNALS__' in window)) document.body.classList.add('browser')
// macOS draws traffic lights inside our toolbar; on Windows the app draws its own title bar and controls.
document.body.classList.add(isMac ? 'mac' : 'win')

// Anything that goes wrong in the web view is kept in Opal's log, where a bug report can find it.
window.addEventListener('error', (e) => void api.logClient(`${e.message} at ${e.filename}:${e.lineno}`).catch(() => {}))
window.addEventListener('unhandledrejection', (e) => void api.logClient(`unhandled: ${String(e.reason)}`).catch(() => {}))

await loadSymbols()

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <ErrorBoundary>
      <App />
    </ErrorBoundary>
  </StrictMode>,
)
