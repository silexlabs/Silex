import {live} from 'lit-html/directives/live.js'
import {html, TemplateResult, nothing} from 'lit-html'
import { WebsiteMeta, WebsiteSettings } from '~/common/types'
import { websiteMetaRead } from '../api' // Adjust as needed
import type { ClientConfig } from '..'
import type { Editor } from 'grapesjs'
import { cmdRenderSection } from './settings'

// ID of the code editor wrapper
export const idCodeWrapper = 'settings-head-wrapper'

export let websiteMeta: WebsiteMeta | null = null
export async function updateInfo() {
  /* @ts-ignore There should be a better way to get Silex config */
  const config = window.silex.config as ClientConfig
  if (!websiteMeta) {
    const { websiteId, storageId } = config
    websiteMeta = await websiteMetaRead({ websiteId, connectorId: storageId })
    config.getEditor().runCommand(cmdRenderSection)
  }
}

// Is the model a site or a page?
export function isSite(model: any) { return !!model.getHtml }

export interface SettingsSection {
  id: string
  label: string
  render: (settings: WebsiteSettings, model: Backbone.Model, editor: Editor) => TemplateResult
  check?: (settings: Record<string, unknown>) => SettingsError | null
}

export interface SettingsError {
  field: string
  message: string
}

/**
 * This is the settings dialog default sections
 * Each section has an entry in the sidebar
 * Each section render as part of the settings form
 * The form is submitted to save the settings with all FormData
 */
export const defaultSections: SettingsSection[] = [{
  id: 'general',
  label: 'General',
  render: (settings, model, editor) => html`
    <div id="settings-general" class="silex-hideable">
      <div class="silex-form__group col2">
        ${!isSite(model) ? html`
          <label class="silex-form__element">
            <h3>Page name</h3>
            <p class="silex-help">Label of the page in the editor, and file name of the published HTML page.</p>
            <input type="text" name="name" .value=${live(model.get('name') || '')}/>
          </label>
          ${editor.runCommand('cms:page-permalink', { settings, model }) ?? nothing}
          ` : nothing }
      </div>
      ${isSite(model) ? html`
        <div class="silex-repo-section">
          <h4 class="silex-repo-section__title">Storage & Publication</h4>
          <p class="silex-help silex-repo-section__help">
            ${websiteMeta?.repoUrl?.includes('gitlab.com') ? html`
              <a href="https://gitlab.com" target="_blank" rel="noopener">GitLab.com</a> is the official free hosting service provided by GitLab Inc.
            ` : nothing}
          </p>
          <div class="silex-repo-section__content">
            ${websiteMeta?.repoUrl ? html`
              ${websiteMeta.forkedFrom && websiteMeta.forkedFrom.name ? html`
                <div class="silex-repo-fork-notice">
                  <div class="silex-repo-fork-notice__header">
                    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                      <circle cx="12" cy="18" r="3"></circle>
                      <circle cx="6" cy="6" r="3"></circle>
                      <circle cx="18" cy="6" r="3"></circle>
                      <path d="M18 9v1a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2V9"></path>
                      <path d="M12 12v3"></path>
                    </svg>
                    <strong>Based on template</strong>
                  </div>
                  <p class="silex-repo-fork-notice__text">
                    This site was created from the template
                    <a href="${websiteMeta.forkedFrom.webUrl ?? '#'}" target="_blank" rel="noopener">${websiteMeta.forkedFrom.name}</a>.
                    Your copy is independent — changes you make here won't affect the original template.
                    ${websiteMeta.forkedFrom.license ? html`<br/>License: <strong>${websiteMeta.forkedFrom.license}</strong>` : nothing}
                  </p>
                  <div class="silex-repo-fork-notice__actions">
                    <a href="${websiteMeta.forkedFrom.webUrl ?? '#'}" target="_blank" rel="noopener" class="silex-repo-fork-notice__link">
                      ⭐ Star template
                    </a>
                    <a href="${websiteMeta.repoUrl}/-/merge_requests/new?merge_request%5Btarget_project_id%5D=${websiteMeta.forkedFrom.id}" target="_blank" rel="noopener" class="silex-repo-fork-notice__link">
                      Contribute changes
                    </a>
                  </div>
                  <p class="silex-repo-fork-notice__contribute">
                    Want to improve the template for everyone? Use "Contribute changes" to propose your modifications back to the original.
                  </p>
                </div>
              ` : nothing}
              <div class="silex-repo-field">
                <label class="silex-repo-field__label">GitLab Project</label>
                <div class="silex-repo-field__input-wrapper">
                  <input type="text" class="silex-repo-field__input" value="${websiteMeta.repoUrl}" readonly />
                  <button type="button" class="silex-repo-field__btn" title="Copy to clipboard" @click=${(e: Event) => {
    navigator.clipboard.writeText(websiteMeta.repoUrl!)
    const btn = e.currentTarget as HTMLButtonElement
    btn.classList.add('silex-repo-field__btn--copied')
    setTimeout(() => btn.classList.remove('silex-repo-field__btn--copied'), 1500)
  }}>
                    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                      <rect x="9" y="9" width="13" height="13" rx="2" ry="2"></rect>
                      <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"></path>
                    </svg>
                  </button>
                  <a class="silex-repo-field__btn" href="${websiteMeta.repoUrl}" target="_blank" rel="noopener" title="Open in GitLab (new tab)">
                    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                      <path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"></path>
                      <polyline points="15 3 21 3 21 9"></polyline>
                      <line x1="10" y1="14" x2="21" y2="3"></line>
                    </svg>
                  </a>
                </div>
              </div>
              <div class="silex-repo-info-grid">
                <div class="silex-repo-info-item">
                  <span class="silex-repo-info-item__label">Project visibility</span>
                  <span class="silex-repo-info-item__value">${websiteMeta.visibility ?? '—'}</span>
                  <span class="silex-repo-info-item__links">
                    <a class="silex-repo-info-item__action" href="${websiteMeta.repoUrl}/edit#js-shared-permissions" target="_blank" rel="noopener">settings</a>
                    <a class="silex-repo-info-item__action" href="https://docs.gitlab.com/user/public_access/" target="_blank" rel="noopener">help</a>
                  </span>
                </div>
                <div class="silex-repo-info-item">
                  <span class="silex-repo-info-item__label">Website visibility</span>
                  <span class="silex-repo-info-item__value">${websiteMeta.pagesVisibility ?? '—'}</span>
                  <span class="silex-repo-info-item__links">
                    <a class="silex-repo-info-item__action" href="${websiteMeta.repoUrl}/edit#pages_access_level" target="_blank" rel="noopener">settings</a>
                    <a class="silex-repo-info-item__action" href="https://docs.gitlab.com/ee/user/project/pages/pages_access_control/" target="_blank" rel="noopener">help</a>
                  </span>
                </div>
              </div>
              ${websiteMeta.pagesUrl ? html`
                <div class="silex-repo-field">
                  <label class="silex-repo-field__label">
                    Published Website
                    ${websiteMeta.lastJob ? html`
                      <span class="silex-repo-field__status silex-repo-field__status--${websiteMeta.lastJob.status?.toLowerCase() ?? 'unknown'}">${websiteMeta.lastJob.status ?? 'unknown'}</span>
                    ` : nothing}
                  </label>
                  <div class="silex-repo-field__input-wrapper">
                    <input type="text" class="silex-repo-field__input" value="${websiteMeta.pagesUrl}" readonly />
                    <button type="button" class="silex-repo-field__btn" title="Copy to clipboard" @click=${(e: Event) => {
    navigator.clipboard.writeText(websiteMeta.pagesUrl!)
    const btn = e.currentTarget as HTMLButtonElement
    btn.classList.add('silex-repo-field__btn--copied')
    setTimeout(() => btn.classList.remove('silex-repo-field__btn--copied'), 1500)
  }}>
                      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                        <rect x="9" y="9" width="13" height="13" rx="2" ry="2"></rect>
                        <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"></path>
                      </svg>
                    </button>
                    <a class="silex-repo-field__btn" href="${websiteMeta.pagesUrl}" target="_blank" rel="noopener" title="Open website (new tab)">
                      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                        <path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"></path>
                        <polyline points="15 3 21 3 21 9"></polyline>
                        <line x1="10" y1="14" x2="21" y2="3"></line>
                      </svg>
                    </a>
                  </div>
                  ${websiteMeta.lastJob?.date ? html`
                    <span class="silex-repo-field__meta">
                      Last published: ${new Date(websiteMeta.lastJob.date).toLocaleString()}
                      ${websiteMeta.lastJob.webUrl ? html`— <a href="${websiteMeta.lastJob.webUrl}" target="_blank" rel="noopener">view logs</a>` : nothing}
                    </span>
                  ` : nothing}
                </div>
              ` : nothing}
            ` : websiteMeta?.createdAt ? html`
              <div class="silex-repo-info-grid">
                <div class="silex-repo-info-item">
                  <span class="silex-repo-info-item__label">Created</span>
                  <span class="silex-repo-info-item__value">${new Date(websiteMeta.createdAt).toLocaleString()}</span>
                </div>
                <div class="silex-repo-info-item">
                  <span class="silex-repo-info-item__label">Updated</span>
                  <span class="silex-repo-info-item__value">${new Date(websiteMeta.updatedAt!).toLocaleString()}</span>
                </div>
              </div>
            ` : html`<p class="silex-repo-section__empty">No repository or publication information available for this site.</p>`
}
          </div>
        </div>
      ` : nothing }
    </div>
  `,
}, {
  id: 'code',
  label: 'Code',
  render: (settings, model) => html`
    <div id="settings-code" class="silex-hideable silex-hidden">
      <div class="silex-form__group">
        <label class="silex-form__element" id="${idCodeWrapper}">
          <p class="silex-help">HTML code which will be inserted in the HEAD tag.</p>
        </label>
      </div>
    </div>
  `,
}]
