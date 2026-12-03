import { Changelog } from './Changelog'
import { Faq } from './Faq'
import { Home } from './Home'

export const pages = { home: Home, faq: Faq, changelog: Changelog }
export type PageName = keyof typeof pages
