/* Where Ithmo lives on the web, and where feedback goes: one place
   (Mission 04 §5). ithmo.com isn't registered yet (Mission 07 §1.6), so
   nothing opens the site or starts an email to it until `confirmed` is true
   (the owner switches it; see "Needs the owner" in docs/PROGRESS.md). */
import { APP_NAME } from './platform'

export const LINKS = {
  website: 'https://ithmo.com',
  feedback: 'feedback@ithmo.com',
  /** Where someone gets Ithmo ("Copy the download link" when no computer is
      found): the latest release for now; the website once it's up, by
      changing this one value */
  download: 'https://github.com/andrew2grand-lang/ithmo-releases/releases/latest',
  confirmed: false,
} as const

/** The site to open, or null while it isn't confirmed */
export function websiteLink(confirmed: boolean = LINKS.confirmed): string | null {
  return confirmed ? LINKS.website : null
}

/** A short feedback email (the version and the OS; a mailto link can't
    attach the log, and long bodies get cut off), or null while the address
    isn't confirmed */
export function feedbackMail(
  about: { version: string; os: string; withLog: boolean },
  confirmed: boolean = LINKS.confirmed,
): string | null {
  if (!confirmed) return null
  const body = [
    `${APP_NAME} ${about.version} · ${about.os}`,
    '',
    about.withLog ? 'The technical log is attached (Ithmo saved it in Downloads).' : '',
    '',
    'What happened:',
  ].join('\n')
  const q = new URLSearchParams({ subject: `${APP_NAME} feedback`, body })
  return `mailto:${LINKS.feedback}?${q.toString().replaceAll('+', '%20')}`
}
