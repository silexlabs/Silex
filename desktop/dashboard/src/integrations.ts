import { computed, ref } from 'vue'
import {
  type Account,
  type AntiFeature,
  type CatalogEntry,
  type Openness,
  type SignIn,
  type Step,
  type Tag,
  askIntegration,
  runStep,
  checkAccount,
  linkWebsite,
  explain,
  integrationAccounts,
  integrationCatalog,
  translate,
  trashWebsite,
  websiteHasRemote,
} from './api'
import { i18n } from './i18n'
import { promptChoice, showError } from './components/AppDialogs.vue'
import { dismiss, toast } from './components/AppToasts.vue'

/** Of the service, shown on its card and its page */
export const OPENNESS: Record<Openness, () => string> = {
  digitalCommons: () => i18n.global.t('Digital commons'),
  freeSoftware: () => i18n.global.t('Free/libre software'),
  openSource: () => i18n.global.t('Open source'),
  openCore: () => i18n.global.t('Open core'),
  sourceAvailable: () => i18n.global.t('Source available'),
  proprietary: () => i18n.global.t('Proprietary'),
}

/** From the most open to the most closed */
export const DEFINITIONS: Record<Openness, () => string> = {
  digitalCommons: () => i18n.global.t('Digital commons: an open resource, managed by a community that sets its rules of use, contribution and governance.'),
  freeSoftware: () => i18n.global.t('Free/libre software: anyone can use, study, change and share it. The project defends these freedoms, or no single company controls it.'),
  openSource: () => i18n.global.t('Open source: the same rights as free/libre software, but the project does not emphasize these freedoms. Often, one company decides alone.'),
  openCore: () => i18n.global.t('Open core: the core is free/libre, but a part is proprietary.'),
  sourceAvailable: () => i18n.global.t('Source available: you can read the code, but the license restricts its use.'),
  proprietary: () => i18n.global.t('Proprietary: the code is closed, so you cannot check everything the software does.'),
}

export const TAGS: Record<Tag, () => string> = {
  hosting: () => i18n.global.t('Hosting'),
  storage: () => i18n.global.t('Storage'),
  team: () => i18n.global.t('Team'),
}

export const ANTI_FEATURES: Record<AntiFeature, () => string> = {
  proprietaryCloud: () => i18n.global.t('Runs on a proprietary cloud'),
  identityVerification: () => i18n.global.t('May ask to verify your identity'),
  freeLicenseRequired: () => i18n.global.t('May require a free/libre license for your content'),
  antiAi: () => i18n.global.t('Has anti-AI terms'),
}

/** What the integrations screen and the sidebar share, for as long as the app runs */
export const catalog = ref<CatalogEntry[] | null>(null)

/** Every account of each program, chosen or not */
export const accounts = ref<Record<string, Account[]>>({})

export type Check = SignIn | 'checking' | { unreachable: ReturnType<typeof explain> }

/** What the server of each chosen account said, by `accountKey` */
export const signIns = ref<Record<string, Check>>({})

const checkedAt = new Map<string, number>()

/** A check older than this is made again when the screen opens */
const STALE = 5 * 60 * 1000

export const accountKey = (integration: string, id: string) => `${integration} ${id}`

/** Everything it needs is on this computer */
export const ready = (entry: CatalogEntry) => entry.steps.every((step) => step.state === 'done')

const LABELS: Record<Step['state'], () => string> = {
  done: () => i18n.global.t('Installed'),
  missing: () => i18n.global.t('Not installed'),
  tooOld: () => i18n.global.t('Too old'),
  broken: () => i18n.global.t('Does not start'),
}

/** What a step lacks, for its badge and the line under it */
export const stepStatus = (step: Step) => ({ label: LABELS[step.state](), detail: step.detail ? translate(step.detail) : '' })

export const chosen = (entry: CatalogEntry) =>
  (accounts.value[entry.id] ?? []).filter((account) => entry.accounts.includes(account.id))

/** An integration in use missing something on this computer, or a chosen account its server turned down */
export const needsYou = (entry: CatalogEntry, account?: Account) =>
  account ? signIns.value[accountKey(entry.id, account.id)] === 'refused' : !ready(entry)

export const problems = computed(() =>
  (catalog.value ?? []).reduce((count, entry) => {
    if (!entry.enabled) return count
    if (!ready(entry)) return count + 1
    return count + chosen(entry).filter((account) => needsYou(entry, account)).length
  }, 0),
)

/** An account a website can sync with: one the user chose, of an integration that syncs */
export interface Place {
  entry: CatalogEntry
  account: Account
}

export const places = computed(() =>
  (catalog.value ?? [])
    .filter((entry) => entry.capacities.includes('sync'))
    .flatMap((entry) => chosen(entry).map((account) => ({ entry, account }))),
)

export const placeLabel = (place: Place) => place.account.summary ?? place.account.name

/** A label asks the name of a new website, which may stay on this computer; without one the website exists and has a name */
export async function askPlace(options: { title: string; label?: string; value: string; confirmLabel: string }) {
  const { t } = i18n.global
  const key = (place: Place) => accountKey(place.entry.id, place.account.id)
  const accountsToChoose = places.value.map((place) => {
    const refused = needsYou(place.entry, place.account)
    return {
      value: key(place),
      label: placeLabel(place),
      tag: place.entry.name,
      detail: refused ? t('Sign in again to use it.') : t('Updated each time you save.'),
      disabled: refused,
    }
  })
  const answer = await promptChoice({
    ...options,
    choices: accountsToChoose.length
      ? {
          legend: t('Where to save it'),
          options: options.label
            ? [{ value: '', label: t('Only on this computer'), detail: t('You can sync it later.') }, ...accountsToChoose]
            : accountsToChoose,
          initial: options.label ? '' : (accountsToChoose.find((other) => !other.disabled) ?? accountsToChoose[0]).value,
          note: (name) =>
            options.label
              ? t('If you choose an account, Silex creates a new project there, named silex_{name}. Each time you save, Silex updates it.', { name })
              : t('Silex creates a new project, named silex_{name}, on the account you choose. Then it sends your website there, and again each time you save.', { name }),
        }
      : undefined,
  })
  return answer && { name: answer.name, place: places.value.find((place) => key(place) === answer.choice) ?? null }
}

/** Answers what the user should read when it failed */
export async function sendToPlace(place: Place, name: string, websiteId: string) {
  const sending = toast(i18n.global.t('Creating the project on {server}…', { server: placeLabel(place) }))
  try {
    await linkWebsite(place.entry.id, place.account.id, name, websiteId)
    return null
  } catch (error) {
    // The server may have turned the account down since the last check
    void check(place.entry, place.account)
    return explain(error)
  } finally {
    dismiss(sending)
  }
}

/** Removes a website just made, unless its server already has a place for it */
async function removeNewWebsite(websiteId: string) {
  try {
    if (await websiteHasRemote(websiteId)) return false
    await trashWebsite(websiteId)
    return true
  } catch {
    return false
  }
}

/** Sends a website just made where the user chose, and says whether it can be opened */
export async function sendNewWebsite({ name, place }: { name: string; place: Place | null }, websiteId: string) {
  if (!place) return true
  const failure = await sendToPlace(place, name, websiteId)
  if (failure) {
    const removed = await removeNewWebsite(websiteId)
    await showError({
      title: removed
        ? i18n.global.t('Silex could not create the website')
        : i18n.global.t('“{name}” is on this computer, but Silex could not send it to {server}', { name, server: placeLabel(place) }),
      ...failure,
    })
  }
  return !failure
}

export async function loadAccounts(entry: CatalogEntry) {
  if (ready(entry)) accounts.value[entry.id] = await integrationAccounts(entry.id)
}

export async function check(entry: CatalogEntry, account: Account) {
  const key = accountKey(entry.id, account.id)
  if (signIns.value[key] === 'checking') return
  signIns.value[key] = 'checking'
  try {
    signIns.value[key] = await checkAccount(entry.id, account.id)
  } catch (error) {
    signIns.value[key] = { unreachable: explain(error) }
  }
  checkedAt.set(key, Date.now())
}

/** Asks the server of every chosen account, those checked a while ago only unless `all` */
export async function checkAccounts(all = false) {
  const asked: Promise<void>[] = []
  for (const entry of catalog.value ?? []) {
    for (const account of chosen(entry)) {
      const at = checkedAt.get(accountKey(entry.id, account.id))
      if (all || at === undefined || Date.now() - at > STALE) asked.push(check(entry, account))
    }
  }
  await Promise.all(asked)
}

export async function loadIntegrations() {
  catalog.value = await integrationCatalog()
  await Promise.all(catalog.value.map(loadAccounts))
}

export async function ask(entry: CatalogEntry, asked: Parameters<typeof askIntegration>[1]) {
  catalog.value = await askIntegration(entry.id, asked)
  const now = catalog.value.find((other) => other.id === entry.id)
  for (const step of now?.steps ?? []) if (step.state === 'done') openedElsewhere.value.delete(stepKey(entry, step.id))
  if (now) await loadAccounts(now)
  return now
}

/** What runs, one key per line or card, so that a second click waits for the first */
export const busy = ref(new Set<string>())

export async function once(key: string, action: () => Promise<void>) {
  if (busy.value.has(key)) return
  busy.value.add(key)
  try {
    await action()
  } finally {
    busy.value.delete(key)
  }
}

/** The steps being run, by `stepKey` */
export const installing = ref(new Set<string>())

/** Why the last run of each step failed, until one works, by `stepKey` */
export const installFailed = ref<Record<string, ReturnType<typeof explain>>>({})

/** The steps whose installer or download page Silex opened, for as long as the app runs, by `stepKey` */
export const openedElsewhere = ref(new Set<string>())

export const stepKey = (entry: CatalogEntry, step: string) => `${entry.id} ${step}`

/** Looks for everything the integration needs, again, and says whether Silex could */
export async function checkAgain(entry: CatalogEntry) {
  let looked = true
  await once(entry.id, async () => {
    try {
      const now = await ask(entry, { kind: 'checkAgain' })
      if (now && ready(now)) await checkAccounts()
    } catch (error) {
      looked = false
      await showError({ title: i18n.global.t('Silex could not look for {program}', { program: entry.program }), ...explain(error) })
    }
  })
  return looked
}

/** Does what a step offers, then looks for what the integration needs again */
export function install(entry: CatalogEntry, step: string) {
  const key = stepKey(entry, step)
  return once(key, async () => {
    installing.value.add(key)
    delete installFailed.value[key]
    try {
      catalog.value = await runStep(entry.id, step)
    } catch (error) {
      installFailed.value[key] = explain(error)
      return
    } finally {
      installing.value.delete(key)
    }
    const now = catalog.value.find((other) => other.id === entry.id)
    if (now?.steps.some((other) => other.id === step && other.action.kind === 'install' && other.action.opensInstaller)) openedElsewhere.value.add(key)
    if (now) await loadAccounts(now)
    if (now && ready(now)) await checkAccounts()
  })
}

/** At the start of the app, so that the sidebar tells of an account turned down before anyone opens the screen */
export async function startIntegrations() {
  try {
    await loadIntegrations()
    await checkAccounts(true)
  } catch {
    // The screen says it when it opens
  }
}
