import type { Editor } from 'grapesjs'
import { toExpression } from '@silexlabs/grapesjs-data-source'
import type { WebsiteSettings } from '~/common/types'
import { fixedExpression, LEGACY_SEO_KEYS, SEO_FIELDS, type SeoKey } from '../cms/seo'

function migrateSettings(settings: WebsiteSettings): WebsiteSettings {
  const result: Record<string, string | undefined> = { ...settings }
  const original = settings as Record<string, string | undefined>
  for (const { key } of SEO_FIELDS) {
    const legacy = key === 'lang' ? undefined : LEGACY_SEO_KEYS[key as Exclude<SeoKey, 'lang'>]
    const value = legacy && original[legacy] ? original[legacy] : original[key]
    if (typeof value === 'string' && value && !toExpression(value)) result[key] = fixedExpression(value)
    else if (typeof value === 'string') result[key] = value
    if (legacy) delete result[legacy]
  }
  return result as WebsiteSettings
}

export function upgradeToSeoExpressions({ editor }: { editor: Editor }): string {
  let count = 0
  editor.UndoManager.skip(() => {
    const site = editor.getModel()
    const siteSettings = (site.get('settings') ?? {}) as WebsiteSettings
    const migratedSite = migrateSettings(siteSettings)
    if (JSON.stringify(migratedSite) !== JSON.stringify(siteSettings)) { site.set('settings', migratedSite); count++ }
    editor.Pages.getAll().forEach(page => {
      const settings = (page.get('settings') ?? {}) as WebsiteSettings
      const migrated = migrateSettings(settings)
      if (JSON.stringify(migrated) !== JSON.stringify(settings)) { page.set('settings', migrated); count++ }
    })
  })
  return count ? `SEO and social settings updated on ${count} site or page settings` : ''
}
