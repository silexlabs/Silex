/* @jest-environment jsdom */
import { describe, expect, it, jest } from '@jest/globals'
import grapesjs from 'grapesjs'
import type { WebsiteSettings } from '~/common/types'
import { EchoContext, type TemplateSyntax } from './render'
import { fixedExpression, renderSeo } from './seo'

describe('SEO publication', () => {
  function publish(siteSettings: WebsiteSettings, pageSettings: WebsiteSettings) {
    const editor = grapesjs.init({ headless: true, storageManager: { autoload: false } })
    const page = editor.Pages.getAll()[0]
    page.set('name', 'Home')
    const syntax = { echo: jest.fn(() => '{{ dynamic }}') } as unknown as TemplateSyntax
    const data = { page, siteSettings, pageSettings: { ...pageSettings }, htmlAttributes: '' }
    renderSeo(syntax, data)
    editor.destroy()
    return { data, syntax }
  }

  it('uses the page title and site description, including zero', () => {
    const { data } = publish({ title: fixedExpression('Site'), 'og:description': fixedExpression('0') }, { title: fixedExpression('Page') })
    expect(data.pageSettings.head).toContain('<title>Page</title>')
    expect(data.pageSettings.head).toContain('content="0"')
  })

  it('uses site values when page values are cleared', () => {
    const { data } = publish({ 'og:title': fixedExpression('Share test') }, { 'og:title': '' })
    expect(data.pageSettings.head).toContain('content="Share test"')
  })

  it('escapes fixed text and renders a dynamic page value', () => {
    const { data, syntax } = publish({ title: fixedExpression('<Site>') }, { title: JSON.stringify([{ type: 'property', propType: 'field', fieldId: 'dynamic', label: 'Dynamic', kind: 'scalar', typeIds: ['String'] }]) })
    expect(data.pageSettings.head).toContain('<title>{{ dynamic }}</title>')
    expect(syntax.echo).toHaveBeenCalledWith(data.page.getMainComponent(), expect.any(Array), EchoContext.TEXT)
  })

  it('escapes language in the html attribute', () => {
    const { data } = publish({ lang: fixedExpression('en" bad="x') }, {})
    expect(data.htmlAttributes).toBe(' lang="en&quot; bad=&quot;x"')
  })

  it('renders a page language expression in the html attribute', () => {
    const expression = JSON.stringify([{ type: 'property', propType: 'field', dataSourceId: 'cms', fieldId: 'language', label: 'Language', kind: 'scalar', typeIds: ['String'] }])
    const { data, syntax } = publish({ lang: fixedExpression('en') }, { lang: expression })
    expect(data.htmlAttributes).toBe(' lang="{{ dynamic }}"')
    expect(syntax.echo).toHaveBeenCalledWith(data.page.getMainComponent(), expect.any(Array), EchoContext.ATTRIBUTE)
  })
})
