// GrapesJs Plugin
import { AdvancedSelectorOptions, initASM, initListeners } from './plugin'
import { Editor } from 'grapesjs'
import en from './locales/en.json'
import fr from './locales/fr.json'
import registerCommands from './commands'
import { registerCapabilities } from './capabilities'
import type { AddCapability, DescribeTool } from '@silexlabs/grapesjs-ai-capabilities'

// For devtools debugging
export const name = '@silexlabs/grapesjs-advanced-selector'

// Re-export selector model functions for programmatic use (MCP bridge, etc.)
export { editStyle, getComponentSelector, setComponentSelector, getSelectors, matchSelectorAll } from './model/GrapesJsSelectors'
export { toString as complexSelectorToString, fromString as complexSelectorFromString } from './model/ComplexSelector'

export default (editor: Editor, opts: Partial<AdvancedSelectorOptions> = {}) => {
  // Defaults
  const options = {
    ...opts,
    i18n: {},
    helpLinks: {
      actionBar: 'https://docs.silex.me/designer/styling/selectors/',
      ...opts.helpLinks,
    },
  } as AdvancedSelectorOptions

  editor.config.selectorManager = {
    ...editor.config.selectorManager,
  }

  if(editor.I18n) {
    editor.I18n.addMessages({
      en: { 'grapesjs-advanced-selector': en },
      fr: { 'grapesjs-advanced-selector': fr },
      ...options.i18n,
    })
  }

  initASM(editor, options)
  initListeners(editor, options)
  registerCommands(editor)

  // Register AI capabilities
  editor.on('ai-capabilities:ready', (addCapability: AddCapability, describeTool: DescribeTool) => {
    registerCapabilities(addCapability, describeTool)
  })
}
