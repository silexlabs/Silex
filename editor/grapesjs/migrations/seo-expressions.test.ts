/* @jest-environment jsdom */
import { describe, expect, it } from '@jest/globals'
import grapesjs from 'grapesjs'
import { fixedText, toExpression } from '@silexlabs/grapesjs-data-source'
import type { WebsiteSettings } from '~/common/types'
import { upgradeToSeoExpressions } from './seo-expressions'

describe('SEO settings migration', () => {
  it('preserves old site and page values and removes legacy keys', () => {
    const editor = grapesjs.init({ headless: true, storageManager: { autoload: false } })
    editor.getModel().set('settings', { title: 'Site', 'og:description': '0' })
    const page = editor.Pages.getAll()[0]
    page.set('settings', { eleventySeoTitle: 'Page', eleventyOGTitle: 'Share' })

    upgradeToSeoExpressions({ editor })

    const siteSettings = editor.getModel().get('settings') as WebsiteSettings
    const pageSettings = page.get('settings') as WebsiteSettings
    expect(fixedText(toExpression(siteSettings.title))).toBe('Site')
    expect(fixedText(toExpression(siteSettings['og:description']))).toBe('0')
    expect(fixedText(toExpression(pageSettings.title))).toBe('Page')
    expect(fixedText(toExpression(pageSettings['og:title']))).toBe('Share')
    expect(pageSettings).not.toHaveProperty('eleventySeoTitle')
    editor.destroy()
  })

  it('keeps the published CMS value when an older page has both settings', () => {
    const editor = grapesjs.init({ headless: true, storageManager: { autoload: false } })
    const page = editor.Pages.getAll()[0]
    page.set('settings', { title: 'Older core title', eleventySeoTitle: 'CMS title', lang: 'fr' })

    upgradeToSeoExpressions({ editor })

    const settings = page.get('settings') as WebsiteSettings
    expect(fixedText(toExpression(settings.title))).toBe('CMS title')
    expect(fixedText(toExpression(settings.lang))).toBe('fr')
    expect(settings).not.toHaveProperty('eleventySeoTitle')
    editor.destroy()
  })
})
