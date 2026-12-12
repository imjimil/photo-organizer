const PROVIDERS: [RegExp, string][] = [
  [/com~apple~CloudDocs|Mobile Documents/, 'iCloud Drive'],
  [/OneDrive/, 'OneDrive'],
  [/GoogleDrive|Google Drive/, 'Google Drive'],
  [/Dropbox/, 'Dropbox'],
  [/CloudStorage[\\/]Box/, 'Box'],
]

/** Which cloud drive a folder belongs to, by where it lives; "the cloud" when it can't tell. */
export function cloudProvider(path: string): string {
  return PROVIDERS.find(([re]) => re.test(path))?.[1] ?? 'the cloud'
}
