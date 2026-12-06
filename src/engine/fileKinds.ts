/* What a file is, by its name (the owner's Send review): images get a small
   picture of themselves on the send list; Word, Excel and PowerPoint files
   their own black-on-white icons; everything else the plain file icon. */

/** The part after the last dot, lower case; none for "photos" or ".png" */
function extension(name: string): string | undefined {
  const dot = name.lastIndexOf('.')
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : undefined
}

/** The same list as the core's (crates/portal-core/src/preview.rs) */
const IMAGES = ['jpg', 'jpeg', 'png', 'gif', 'webp', 'bmp', 'heic', 'heif', 'tif', 'tiff', 'avif']

export function isImageName(name: string): boolean {
  const ext = extension(name)
  return !!ext && IMAGES.includes(ext)
}

export type OfficeKind = 'word' | 'excel' | 'powerpoint'

const OFFICE: Record<string, OfficeKind> = {
  doc: 'word',
  docx: 'word',
  docm: 'word',
  dotx: 'word',
  dotm: 'word',
  xls: 'excel',
  xlsx: 'excel',
  xlsm: 'excel',
  xlsb: 'excel',
  xltx: 'excel',
  xltm: 'excel',
  ppt: 'powerpoint',
  pptx: 'powerpoint',
  pptm: 'powerpoint',
  ppsx: 'powerpoint',
  pps: 'powerpoint',
  potx: 'powerpoint',
}

/** A Word, Excel or PowerPoint file, or null */
export function officeKind(name: string): OfficeKind | null {
  const ext = extension(name)
  return (ext && OFFICE[ext]) || null
}
