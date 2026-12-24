/* Where Ithmo lives on the web: one place (Mission 04 §5). ithmo.com isn't
   registered yet (Mission 07 §1.6), so nothing opens the site until `confirmed` is
   true (the owner switches it; see "Needs the owner" in docs/PROGRESS.md). There's
   no email address here or anywhere in the app: a report is a file (Mission 11 §11.2). */

export const LINKS = {
  website: 'https://ithmo.com',
  /** Where someone gets Ithmo ("Copy the download link" when no computer is
      found): the latest release for now; the website once it's up, by
      changing this one value */
  download: 'https://github.com/andrew2grand-lang/ithmo-releases/releases/latest',
  /** The page with the form for reports, like 'https://ithmo.com/report'. Empty until
      it's there. With it set, Save report becomes Send report; docs/REPORTS.md says
      what has to be ready first. */
  reportForm: '',
  confirmed: false,
} as const

/** The site to open, or null while it isn't confirmed */
export function websiteLink(confirmed: boolean = LINKS.confirmed): string | null {
  return confirmed ? LINKS.website : null
}

/** The form for reports, or null while there's none. Only a page of Ithmo's own site:
    the app may open no other (src-tauri/capabilities/default.json). */
export function reportForm(address: string = LINKS.reportForm): string | null {
  return address.startsWith(`${LINKS.website}/`) ? address : null
}
