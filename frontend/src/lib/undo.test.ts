import { describe, expect, it } from 'vitest'
import { createUndo, groupIds, type UndoEntry } from './undo'

/** An entry that logs what ran, so order and pairing show in one array. */
const entry = (label: string, log: string[], fail = false): UndoEntry => ({
  label,
  undo: async () => {
    if (fail) throw new Error(`${label} failed`)
    log.push(`undo ${label}`)
  },
  redo: async () => {
    log.push(`redo ${label}`)
  },
})

describe('createUndo', () => {
  it('undoes the newest first, then redoes it', async () => {
    const log: string[] = []
    const u = createUndo()
    u.push(entry('Rating', log))
    u.push(entry('Tag', log))
    expect(u.peek()).toEqual({ undo: 'Tag', redo: undefined })
    expect(await u.undo()).toBe('Tag')
    expect(u.peek()).toEqual({ undo: 'Rating', redo: 'Tag' })
    expect(await u.redo()).toBe('Tag')
    expect(log).toEqual(['undo Tag', 'redo Tag'])
  })

  it('has nothing to do when empty', async () => {
    const u = createUndo()
    expect(await u.undo()).toBeNull()
    expect(await u.redo()).toBeNull()
    expect(u.peek()).toEqual({ undo: undefined, redo: undefined })
  })

  it('forgets what could be redone once something new happens', async () => {
    const log: string[] = []
    const u = createUndo()
    u.push(entry('Rating', log))
    await u.undo()
    u.push(entry('Favorite', log))
    expect(u.peek().redo).toBeUndefined()
  })

  it('keeps only the newest entries', async () => {
    const log: string[] = []
    const u = createUndo(3)
    for (const l of ['a', 'b', 'c', 'd']) u.push(entry(l, log))
    expect([await u.undo(), await u.undo(), await u.undo(), await u.undo()]).toEqual(['d', 'c', 'b', null])
  })

  it('runs presses one after another, never together', async () => {
    const log: string[] = []
    let release = () => {}
    const slow: UndoEntry = {
      label: 'slow',
      undo: () => new Promise<void>((r) => (release = () => (log.push('undo slow'), r()))),
      redo: async () => {},
    }
    const u = createUndo()
    u.push(entry('first', log))
    u.push(slow)
    const a = u.undo()
    const b = u.undo()
    await Promise.resolve()
    expect(log).toEqual([]) // the second waits for the first
    release()
    expect([await a, await b]).toEqual(['slow', 'first'])
    expect(log).toEqual(['undo slow', 'undo first'])
  })

  it('drops an entry whose undo fails, and says why', async () => {
    const log: string[] = []
    const u = createUndo()
    u.push(entry('Rating', log))
    u.push(entry('Gone', log, true))
    await expect(u.undo()).rejects.toThrow('Gone failed')
    expect(u.peek()).toEqual({ undo: 'Rating', redo: undefined })
  })

  it('tells subscribers when the stack changes, and clears', async () => {
    const log: string[] = []
    const u = createUndo()
    const seen: Array<string | undefined> = []
    const off = u.subscribe(() => seen.push(u.peek().undo))
    u.push(entry('Rating', log))
    await u.undo()
    u.clear()
    off()
    u.push(entry('After', log))
    expect(seen).toEqual(['Rating', undefined, undefined])
  })
})

describe('groupIds', () => {
  it('groups photos by the value each had, so undo restores each its own', () => {
    expect(groupIds([[1, 3], [2, 0], [3, 3], [4, undefined]])).toEqual([[3, [1, 3]], [0, [2]], [undefined, [4]]])
  })

  it('treats arrays by value (a crop is the same crop wherever it is)', () => {
    expect(groupIds([[1, [0, 0, 1, 1]], [2, [0, 0, 1, 1]]])).toEqual([[[0, 0, 1, 1], [1, 2]]])
  })
})
