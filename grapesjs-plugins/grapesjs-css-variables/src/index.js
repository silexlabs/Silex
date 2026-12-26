import { variablesPlugin } from './variables.js'
import { setupStyleManager } from './style-manager.js'
import { registerCommands, registerCapabilities } from './capabilities.js'
import en from './locales/en.json'
import fr from './locales/fr.json'

export default (editor, opts = {}) => {
  const options = {
    // Which variable types to enable
    enableColors: true,
    enableSizes: true,
    enableTypography: true,
    // Pre-defined variables for first load
    presets: [],
    // i18n overrides
    i18n: {},
    ...opts,
  }

  editor.I18n && editor.I18n.addMessages({
    en: { 'grapesjs-css-variables': en },
    fr: { 'grapesjs-css-variables': fr },
    ...options.i18n,
  })

  variablesPlugin(editor, options)
  setupStyleManager(editor, options)
  registerCommands(editor)

  // Register AI capabilities if grapesjs-ai-capabilities is loaded
  editor.on('ai-capabilities:ready', (addCapability, describeTool) => {
    registerCapabilities(addCapability, describeTool)
  })
}

export { cmdOpenVariables } from './variables.js'
export { cmdListVars, cmdSetVar, cmdRemoveVar, cmdRenameVar } from './capabilities.js'
