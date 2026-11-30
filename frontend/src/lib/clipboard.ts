import { api } from '../api'

export async function copyImage(path: string) {
  const blob = await fetch(api.src(path)).then((r) => r.blob())
  let png = blob
  if (blob.type !== 'image/png') {
    const bmp = await createImageBitmap(blob)
    const c = new OffscreenCanvas(bmp.width, bmp.height)
    c.getContext('2d')!.drawImage(bmp, 0, 0)
    png = await c.convertToBlob({ type: 'image/png' })
  }
  await navigator.clipboard.write([new ClipboardItem({ 'image/png': png })])
}

/** Copies the transcribed words of one or more images, separated by blank lines. */
export async function copyText(ids: number[]): Promise<number> {
  const texts = (await Promise.all(ids.map((id) => api.imageDetail(id).then((d) => d.text.trim(), () => '')))).filter(Boolean)
  if (texts.length) await navigator.clipboard.writeText(texts.join('\n\n'))
  return texts.length
}
