import type { Editor, Page } from 'grapesjs'
import { html } from 'lit-html'
import { fixedText, toExpression, FIXED_TOKEN_ID } from '@silexlabs/grapesjs-data-source'
import type { WebsiteSettings } from '~/common/types'
import { cmdAddSection } from '../settings'
import { EchoContext, type TemplateSyntax } from './render'

export const SEO_FIELDS = [
  { key: 'lang', label: 'Language', help: 'The language code for this website or page, such as en or fr.', context: EchoContext.ATTRIBUTE },
  { key: 'title', label: 'Title', help: 'The browser and search result title.', context: EchoContext.TEXT },
  { key: 'description', label: 'Description', help: 'The description shown in search results.', context: EchoContext.ATTRIBUTE },
  { key: 'favicon', label: 'Favicon', help: 'A URL or relative path to the browser icon.', context: EchoContext.URL },
  { key: 'og:title', label: 'Title', help: 'The title shown when this page is shared.', context: EchoContext.ATTRIBUTE },
  { key: 'og:description', label: 'Description', help: 'The description shown when this page is shared.', context: EchoContext.ATTRIBUTE },
  { key: 'og:image', label: 'Image', help: 'The full URL of the image shown when this page is shared.', context: EchoContext.URL },
] as const

export type SeoKey = typeof SEO_FIELDS[number]['key']

export const LEGACY_SEO_KEYS: Record<Exclude<SeoKey, 'lang'>, string> = {
  title: 'eleventySeoTitle', description: 'eleventySeoDescription', favicon: 'eleventyFavicon',
  'og:title': 'eleventyOGTitle', 'og:description': 'eleventyOGDescription', 'og:image': 'eleventyOGImage',
}

export function fixedExpression(value: string): string {
  return JSON.stringify([{ type: 'property', propType: 'field', fieldId: FIXED_TOKEN_ID, label: 'Fixed value', kind: 'scalar', typeIds: ['String'], options: { value } }])
}

function fixedField(settings: WebsiteSettings, key: SeoKey, label: string, help: string) {
  const value = settings[key] ?? ''
  const text = fixedText(toExpression(value)) ?? (value.startsWith('[') ? '' : value)
  return html`<label class="silex-form__element">
    <h3>${label}</h3><p class="silex-help">${help}</p>
    <input type="text" .value=${text} @input=${(event: Event) => {
  const input = event.currentTarget as HTMLInputElement
  ;(input.nextElementSibling as HTMLInputElement).value = input.value ? fixedExpression(input.value) : ''
}}>
    <input type="hidden" name=${key} .value=${text ? fixedExpression(text) : ''}>
  </label>`
}

function expressionField(editor: Editor, page: Page, settings: WebsiteSettings, key: SeoKey, label: string, help: string) {
  return html`<div class="silex-form__element">
    <state-editor name=${key} value=${settings[key] ?? ''} .editor=${editor} .selected=${page.getMainComponent()} default-fixed>
      <label slot="label">${label}</label>
    </state-editor>
    <p class="silex-help">${help}</p>
  </div>`
}

export function seoSettings(editor: Editor): void {
  for (const siteOrPage of ['site', 'page'] as const) {
    for (const [id, keys] of [
      ['seo', SEO_FIELDS.slice(0, 4)], ['social', SEO_FIELDS.slice(4)],
    ] as const) {
      editor.runCommand(cmdAddSection, {
        section: {
          id, label: id === 'seo' ? 'SEO' : 'Social',
          render: (settings: WebsiteSettings, model: Backbone.Model) => html`
            <div id="settings-${id}" class="silex-hideable silex-hidden">
              <div class="silex-form__group col2">
                ${keys.map(({ key, label, help }) => siteOrPage === 'site'
    ? fixedField(settings, key, label, help)
    : expressionField(editor, model as Page, settings, key, label, help))}
              </div>
            </div>`,
        }, siteOrPage, position: id === 'seo' ? 1 : 2,
      })
    }
  }
}

function escapeHtml(value: string): string {
  return value.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')
}

export function renderSeo(syntax: TemplateSyntax, data: { page: Page, siteSettings: WebsiteSettings, pageSettings: WebsiteSettings, htmlAttributes: string }): void {
  const { page, siteSettings, pageSettings } = data
  const body = page.getMainComponent()
  const values = Object.fromEntries(SEO_FIELDS.map(({ key, context }) => {
    const pageExpression = toExpression(pageSettings[key])
    const expression = pageExpression?.length ? pageExpression : toExpression(siteSettings[key])
    if (!expression?.length) return [key, '']
    const fixed = fixedText(expression)
    return [key, fixed !== null ? escapeHtml(fixed) : syntax.echo(body, expression, context)]
  })) as Record<SeoKey, string>
  const title = values.title || escapeHtml(page.getName())
  const tags = [title && `<title>${title}</title>`, values.favicon && `<link rel="icon" href="${values.favicon}" />`,
    ...(['description', 'og:title', 'og:description', 'og:image'] as const).map(key => values[key] && `<meta name="${key}" property="${key}" content="${values[key]}"/>`),
  ].filter(Boolean).join('\n')
  pageSettings.head = [pageSettings.head, tags].filter(Boolean).join('\n')
  if (values.lang) data.htmlAttributes += ` lang="${values.lang}"`
}
