/** A name as Opal keeps it: no quotes (they would end a search phrase), single spaces. */
export const cleanName = (name: string) => name.replace(/["“”]/g, '').trim().split(/\s+/).join(' ')

/** The search that shows one named person's photos. */
export const personQuery = (name: string) => `person:"${cleanName(name)}"`

/** Someone other than `id` already called `name` (naming them alike merges the two). */
export const namedLike = <P extends { id: number; name: string | null }>(people: P[], id: number, name: string) =>
  people.find((p) => p.id !== id && p.name !== null && cleanName(p.name).toLowerCase() === cleanName(name).toLowerCase())
