import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import App from './App'
import './styles/tokens.css'
import './styles/app.css'
import './styles/viewer.css'

if (!('__TAURI_INTERNALS__' in window)) document.body.classList.add('browser')
// macOS draws traffic lights inside our title bar; Windows keeps its own title bar above the content.
document.body.classList.add(navigator.userAgent.includes('Mac') ? 'mac' : 'win')

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
)
