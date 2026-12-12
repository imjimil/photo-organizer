import { describe, expect, it } from 'vitest'
import { cloudProvider } from './cloud'

describe('cloudProvider', () => {
  it('names the provider from where the folder lives', () => {
    expect(cloudProvider('/Users/a/Library/Mobile Documents/com~apple~CloudDocs/Trips')).toBe('iCloud Drive')
    expect(cloudProvider('/Users/a/Library/CloudStorage/OneDrive-Personal/Pictures')).toBe('OneDrive')
    expect(cloudProvider('/Users/a/Library/CloudStorage/GoogleDrive-a@b.com/My Drive')).toBe('Google Drive')
    expect(cloudProvider('/Users/a/Library/CloudStorage/Dropbox/Camera Uploads')).toBe('Dropbox')
    expect(cloudProvider('C:\\Users\\a\\OneDrive - Contoso\\Pictures')).toBe('OneDrive')
    expect(cloudProvider('C:\\Users\\a\\Google Drive\\Photos')).toBe('Google Drive')
    expect(cloudProvider('/Users/a/Library/CloudStorage/Box-Box/x')).toBe('Box')
  })

  it('falls back to "the cloud" for anything else', () => {
    expect(cloudProvider('/Volumes/NAS/Photos')).toBe('the cloud')
  })
})
