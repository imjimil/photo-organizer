import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createNoteSaver } from './note'

describe('createNoteSaver', () => {
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => vi.useRealTimers())

  it('saves once typing has paused', async () => {
    const save = vi.fn(async () => {})
    const s = createNoteSaver('', save)
    s.change('a')
    s.change('ab')
    await vi.advanceTimersByTimeAsync(599)
    expect(save).not.toHaveBeenCalled()
    await vi.advanceTimersByTimeAsync(1)
    expect(save).toHaveBeenCalledExactlyOnceWith('ab')
  })

  it('flush saves pending text at once', async () => {
    const save = vi.fn(async () => {})
    const s = createNoteSaver('', save)
    s.change('left the viewer')
    await s.flush()
    expect(save).toHaveBeenCalledExactlyOnceWith('left the viewer')
    await vi.advanceTimersByTimeAsync(1000)
    expect(save).toHaveBeenCalledTimes(1)
  })

  it('never saves the same text twice, or text that did not change', async () => {
    const save = vi.fn(async () => {})
    const s = createNoteSaver('x', save)
    await s.flush()
    s.change('x')
    await vi.advanceTimersByTimeAsync(1000)
    expect(save).not.toHaveBeenCalled()
    s.change('y')
    await s.flush()
    s.change('y')
    await s.flush()
    expect(save).toHaveBeenCalledExactlyOnceWith('y')
  })

  it('trims before comparing, so trailing spaces are not a change', async () => {
    const save = vi.fn(async () => {})
    const s = createNoteSaver('hello', save)
    s.change('hello  ')
    await s.flush()
    expect(save).not.toHaveBeenCalled()
  })

  it('reports when a save lands', async () => {
    const saved = vi.fn()
    const s = createNoteSaver('', async () => {}, saved)
    s.change('z')
    await s.flush()
    expect(saved).toHaveBeenCalledOnce()
  })

  it('a failed save is not reported as saved, and the same text can be saved again', async () => {
    const saved = vi.fn()
    let fail = true
    const save = vi.fn(async () => {
      if (fail) throw new Error('disk full')
    })
    const s = createNoteSaver('', save, saved)
    s.change('k')
    await s.flush()
    expect(saved).not.toHaveBeenCalled()
    fail = false
    s.change('k')
    await s.flush()
    expect(save).toHaveBeenCalledTimes(2)
    expect(saved).toHaveBeenCalledOnce()
  })

  it('keeps text whose save failed, so leaving the photo saves it', async () => {
    const save = vi.fn().mockRejectedValueOnce(new Error('disk')).mockResolvedValue(undefined)
    const s = createNoteSaver('', save)
    s.change('do not lose me')
    await vi.advanceTimersByTimeAsync(600)
    await s.flush() // the viewer closes
    expect(save).toHaveBeenLastCalledWith('do not lose me')
    expect(save).toHaveBeenCalledTimes(2)
  })
})
