import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import App from './App'
import { isMac } from './api'
import { loadSymbols } from './lib/symbols'
import './styles/tokens.css'
import './styles/app.css'
import './styles/viewer.css'
import './styles/windows.css'

if (!('__TAURI_INTERNALS__' in window)) document.body.classList.add('browser')
// macOS draws traffic lights inside our toolbar; on Windows the app draws its own title bar and controls.
document.body.classList.add(isMac ? 'mac' : 'win')

await loadSymbols()

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
)
