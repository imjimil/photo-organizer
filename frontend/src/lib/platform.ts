export const inTauri = '__TAURI_INTERNALS__' in window
/** Browser previews can render either platform's design: `?platform=win` or `?platform=mac`. */
const forced = !inTauri && (import.meta.env.DEV || import.meta.env.MODE === 'site') ? new URLSearchParams(location.search).get('platform') : null

export const isMac = forced ? forced === 'mac' : navigator.userAgent.includes('Mac')
