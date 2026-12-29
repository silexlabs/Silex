import type { Component, Editor } from 'grapesjs'
import { toExpression } from '@silexlabs/grapesjs-data-source'
import type { WebsiteSettings } from '~/common/types'
import { t } from '../../i18n'

const GROUP = 'seo-validation'

function imagesMissingAlt(component: Component): Component[] {
  const images: Component[] = []
  const visit = (current: Component) => {
    if (current.get('tagName')?.toLowerCase() === 'img' && !Object.prototype.hasOwnProperty.call(current.getAttributes(), 'alt')) images.push(current)
    current.components().forEach(visit)
  }
  visit(component)
  return images
}

export function checkSeoTags(editor: Editor, siteSettings: WebsiteSettings): void {
  editor.Pages.getAll().forEach(page => {
    const pageSettings = (page.get('settings') ?? {}) as WebsiteSettings
    const pageName = page.getName() || 'Unnamed page'
    const pageId = page.getId()
    const body = page.getMainComponent()
    const componentId = body?.getId()
    const notify = (id: string, message: string, component = componentId) => editor.runCommand('notifications:add', { id: `seo-validation-${id}`, type: 'warning', message, componentId: component, group: GROUP })
    if (body) imagesMissingAlt(body).forEach(image => notify(`alt-${image.getId()}`, `Page "${pageName}": Image is missing an alt attribute. Add alt text, or use alt="" for decorative images.`, image.getId()))
    const missing = (key: 'lang' | 'title' | 'description') => !toExpression(pageSettings[key])?.length && !toExpression(siteSettings[key])?.length
    if (missing('lang')) notify(`lang-${pageId}`, t(editor, 'Page "{pageName}": Missing lang attribute on &lt;html&gt; tag. This is important for accessibility and SEO.', { pageName }))
    if (missing('title')) notify(`title-${pageId}`, `Page "${pageName}": Missing &lt;title&gt; tag. This is critical for SEO.`)
    if (missing('description')) notify(`description-${pageId}`, `Page "${pageName}": Missing meta description. This is important for SEO and search results display.`)
    const head = `${siteSettings.head ?? ''}\n${pageSettings.head ?? ''}`
    if (!/<link[^>]*rel\s*=\s*["']canonical["'][^>]*>/i.test(head)) notify(`canonical-${pageId}`, `Page "${pageName}": Missing canonical link. This helps prevent duplicate content issues.`)
    if (!/<link[^>]*rel\s*=\s*["']alternate["'][^>]*>/i.test(head)) notify(`alternate-${pageId}`, `Page "${pageName}": Missing alternate links (hreflang). Consider adding these for multilingual sites.`)
  })
}
