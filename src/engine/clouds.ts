import type { CloudPlace } from './types'

/** Whose cloud it is, in a sentence: "Downloading from iCloud", "…from the cloud" */
export const cloudName: Record<CloudPlace, string> = {
  icloud: 'iCloud',
  one_drive: 'OneDrive',
  google_drive: 'Google Drive',
  dropbox: 'Dropbox',
  other: 'the cloud',
}
