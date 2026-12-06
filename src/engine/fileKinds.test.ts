import { describe, expect, it } from 'vitest'
import { isImageName, officeKind } from './fileKinds'

// The owner's Send review: images on the send list show a small picture of
// themselves; Word, Excel and PowerPoint files have their own icons; the
// rest keep the plain file icon
describe('file kinds by name', () => {
  it('knows an image', () => {
    for (const name of ['beach.jpg', 'B.JPEG', 'shot.png', 'IMG_2041.HEIC', 'a.heif', 'b.webp', 'c.gif', 'd.tiff', 'e.bmp', 'f.avif']) {
      expect(isImageName(name), name).toBe(true)
    }
    for (const name of ['plan.pdf', 'photos', 'jpg', '.png', 'notes.png.txt']) expect(isImageName(name), name).toBe(false)
  })

  it('knows Word, Excel and PowerPoint, and nothing else', () => {
    expect(officeKind('Proposal.docx')).toBe('word')
    expect(officeKind('old.DOC')).toBe('word')
    expect(officeKind('Budget 2027.xlsx')).toBe('excel')
    expect(officeKind('macros.xlsm')).toBe('excel')
    expect(officeKind('Pitch deck.pptx')).toBe('powerpoint')
    expect(officeKind('show.ppsx')).toBe('powerpoint')
    expect(officeKind('data.csv')).toBeNull()
    expect(officeKind('report.pdf')).toBeNull()
    expect(officeKind('docx')).toBeNull()
  })
})
