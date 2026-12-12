import { Component, type ReactNode } from 'react'
import { api } from '../api'

/** If any part of the window throws, it shows a way back instead of an empty window, and the error goes in the log. */
export class ErrorBoundary extends Component<{ children: ReactNode }, { error: Error | null }> {
  state = { error: null as Error | null }

  static getDerivedStateFromError(error: Error) {
    return { error }
  }

  componentDidCatch(error: Error, info: { componentStack?: string | null }) {
    void api.logClient(`crashed: ${error.message}\n${error.stack ?? ''}\n${info.componentStack ?? ''}`).catch(() => {})
  }

  render() {
    if (!this.state.error) return this.props.children
    return (
      <div className="crashed" role="alert">
        <h1>Something went wrong</h1>
        <p>Your photos and library are safe. Reload to pick up where you were.</p>
        <button className="btn primary" onClick={() => location.reload()}>Reload</button>
        <details>
          <summary>Details</summary>
          <pre>{this.state.error.message}</pre>
        </details>
      </div>
    )
  }
}
