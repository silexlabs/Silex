/*
 * Silex website builder, free/libre no-code tool for makers.
 * Copyright (c) 2023 lexoyo and Silex Labs foundation
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Affero General Public License as published by
 * the Free Software Foundation, version 3 of the License.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU Affero General Public License for more details.
 *
 * You should have received a copy of the GNU Affero General Public License
 * along with this program.  If not, see <https://www.gnu.org/licenses/>.
 */


// Keys of the page settings in the website data, named before Hugo was a target
export const PAGE_DATA_KEY = 'eleventyPageData'
export const PERMALINK_KEY = 'eleventyPermalink'
export const PAGE_SIZE_KEY = 'eleventyPageSize'

const SETTING_LABELS: Record<string, string> = {
  [PAGE_DATA_KEY]: 'Page data',
  [PERMALINK_KEY]: 'Permalink',

}

export function getSettingLabel(key: string): string {
  return SETTING_LABELS[key] ?? key
}
