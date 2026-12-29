import dataSourcePlugin, { DataSourceEditorOptions, DATA_SOURCE_ERROR, IDataSource } from '@silexlabs/grapesjs-data-source'
import { ClientConfig } from '../../config'
import { getZeroConfig } from './config'
import { eleventy } from './eleventy'
import { hugo } from './hugo'
import { zola } from './zola'
import ssgs, { getSsgId } from './ssg'
import pageSettings from './page-settings'
import siteSettings from './site-settings'
import states from './states'
import DataSource from './DataSource'
import merge from 'deepmerge'
import { WebsiteSettings } from '~/common/types'
import blocks from './blocks'
import buttons from './buttons'
import traits from './traits'
import collectionPages from './collection-pages'
import pageBindings from './page-bindings'
import { Editor } from 'grapesjs'
import { eleventyFilters } from './filters'
import { seoSettings } from './seo'
import { checkSeoTags } from './seo-validation'
import { ClientEvent } from '../../events'

export const CMS_SETTINGS_SECTION_ID = 'CMS_SETTINGS_SECTION_ID'

export interface EleventyPluginOptions extends DataSourceEditorOptions {
  // Enable the publication to 11ty version > 2
  // Default: true
  esModule?: boolean,
  // Add cache buster to graphql queries
  // Default: false
  cacheBuster?: boolean,
  // 11ty fetch plugin options
  // https://www.11ty.dev/docs/plugins/fetch/
  fetchPluginSettings?: object | false,
  // Internationalization plugin enabled to add specific filters
  // https://www.11ty.dev/docs/plugins/i18n/
  i18nPlugin?: boolean,
}

export interface Silex11tyPluginWebsiteSettings extends WebsiteSettings {
  eleventyPageData?: string,
  eleventyPermalink?: string,
  eleventyPageSize?: string,
  silexLanguagesList?: string,
  silexLanguagesDefault?: string,
  eleventyNavigationKey?: string,
  eleventyNavigationTitle?: string,
  eleventyNavigationOrder?: string,
  eleventyNavigationParent?: string,
  eleventyNavigationUrl?: string,
  // Client side settings
  eleventyI18n?: boolean,
  eleventyFetch?: boolean,
  eleventyImage?: boolean,
}

export function openCmsSettingsDialog(editor: Editor, title: string, content: HTMLElement) {
  const footer = document.createElement('div')
  footer.innerHTML = `
    <hr>
    <footer>
      <button class="silex-button silex-button--primary" data-action="settings">Go to Settings</button>
      <button class="silex-button silex-button--secondary" data-action="close">Close</button>
    </footer>
  `
  footer.querySelector('[data-action="settings"]')?.addEventListener('click', () => {
    editor.Modal.close()
    editor.runCommand('open-settings', { sectionId: CMS_SETTINGS_SECTION_ID })
  })
  footer.querySelector('[data-action="close"]')?.addEventListener('click', () => {
    editor.Modal.close()
  })
  content.append(footer)
  editor.Modal.open({ title, content })
}

export default function (editor: Editor, { clientConfig, ...options }: Partial<EleventyPluginOptions> & { clientConfig: ClientConfig }) {
  const filters = [
    ...eleventyFilters,
    'liquid',
    ...(options.filters ?? []),
  ]

  // Options with default
  const opts = merge(
    getZeroConfig(editor) as EleventyPluginOptions,
    options,
    { arrayMerge: (_, sourceArray) => sourceArray }, // Do not merge arrays by concatenation, just replace if present
  ) as EleventyPluginOptions

  dataSourcePlugin(editor, {
    ...opts,
    filters,
  } as DataSourceEditorOptions)

  DataSource(editor, opts)
  const ssgList = { eleventy: eleventy(editor, opts), hugo: hugo(editor), zola: zola(editor) }
  pageSettings(editor, opts)
  siteSettings(editor, opts, () => getSsgId(editor, clientConfig) === 'eleventy')
  seoSettings(editor)
  editor.on(ClientEvent.PUBLISH_START, ({ siteSettings }: { siteSettings: WebsiteSettings }) => checkSeoTags(editor, siteSettings))
  collectionPages(editor, opts)
  pageBindings(editor)
  states(editor, () => ssgList[getSsgId(editor, clientConfig)].pageStates)
  ssgs(editor, clientConfig, ssgList)
  blocks(editor)
  buttons(editor)
  traits(editor)

  // Add styles on the editor to override the default colors
  document.head.insertAdjacentHTML('beforeend', `<style>
    :root {
      --ds-lowlight: #292929 !important;
      --tertiary-color: #a291ff !important;
      --ds-highlight: #a291ff !important;
    }
  </style>`)

  // Handle data source connection errors (for registered data sources, e.g. on load/refresh)
  // Only show the dialog for the first 10 seconds after editor load
  function handleDataSourceError(message: string, dataSource: IDataSource) {
    console.error('[Silex CMS] Data source connection error:', message, dataSource)

    const content = document.createElement('div')
    content.innerHTML = `
      <p><strong>${dataSource?.label || 'Data source'}</strong></p>
      <p>${message}</p>
    `
    openCmsSettingsDialog(editor, 'Data Source Error', content)
  }

  // Only display this error at load time
  editor.on(DATA_SOURCE_ERROR, handleDataSourceError)
  setTimeout(() => {
    editor.off(DATA_SOURCE_ERROR, handleDataSourceError)
  }, 10000)

  return editor
}
