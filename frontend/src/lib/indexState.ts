type Counts = { images: number; read: number; understood: number; seen: number; failed: number }

/** Whether indexing has work left, and how many photos couldn't be read. A failed photo is not "left": it
 *  waits for Retry in the attention list, so it must not keep the sidebar offering a Resume that does nothing. */
export function indexState(o: Counts): { pending: boolean; failed: number } {
  const left = (done: number, of: number) => done + o.failed < of
  return { pending: o.images > 0 && (left(o.read, o.images) || left(o.understood, o.read) || left(o.seen, o.images)), failed: o.failed }
}
