<script setup lang="ts">
import { computed, nextTick, onMounted, ref, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import AccountDialog from '../components/AccountDialog.vue'
import AccountLine from '../components/AccountLine.vue'
import ExternalLink from '../components/ExternalLink.vue'
import IntegrationCard from '../components/IntegrationCard.vue'
import StepsDialog from '../components/StepsDialog.vue'
import { confirm, showError } from '../components/AppDialogs.vue'
import { toast } from '../components/AppToasts.vue'
import { type Account, type CatalogEntry, type Openness, disconnectAccount, explain } from '../api'
import {
  accountKey,
  accounts,
  ask,
  catalog,
  check,
  checkAccounts,
  chosen,
  busy,
  once,
  loadAccounts,
  loadIntegrations,
  needsYou,
  problems,
  ready,
  signIns,
} from '../integrations'

const { t, locale } = useI18n()
const heading = useTemplateRef<HTMLHeadingElement>('heading')

const failed = ref<ReturnType<typeof explain> | null>(null)
const status = ref('')

/** The integration whose steps are shown, read from the catalog so that it changes as they are done */
const settingUp = ref<{ id: string; from: Element | null } | null>(null)
const settingUpEntry = computed(() => catalog.value?.find((entry) => entry.id === settingUp.value?.id))

async function addAfterSteps(entry: CatalogEntry) {
  const from = settingUp.value?.from ?? null
  settingUp.value = null
  await add(entry, from)
}

const adding = ref<{ entry: CatalogEntry; account?: Account; others?: Account[]; from: Element | null } | null>(null)

async function load() {
  failed.value = null
  status.value = t('Loading the integrations…')
  try {
    await loadIntegrations()
    status.value = ''
    await checkAccounts()
  } catch (error) {
    failed.value = explain(error)
    status.value = ''
  }
}

const route = useRoute()
const router = useRouter()

onMounted(async () => {
  await load()
  // From the page of an integration
  const { setUp } = route.query
  if (typeof setUp !== 'string') return
  // So that going back to this page does not open it again
  await router.replace({ query: {} })
  const entry = catalog.value?.find((other) => other.id === setUp)
  if (entry && ready(entry)) add(entry, null)
  else settingUp.value = { id: setUp, from: null }
})

/** One line per account the user chose, and one for a used program Silex cannot run */
interface Line {
  entry: CatalogEntry
  account?: Account
}

const lineNeedsYou = (line: Line) => needsYou(line.entry, line.account)

const lines = computed(() => {
  const list: Line[] = []
  for (const entry of catalog.value ?? []) {
    if (!entry.enabled) continue
    if (!ready(entry)) list.push({ entry })
    else for (const account of chosen(entry)) list.push({ entry, account })
  }
  const name = (line: Line) => line.account?.name ?? line.entry.name
  return list.sort((a, b) => Number(lineNeedsYou(b)) - Number(lineNeedsYou(a)) || name(a).localeCompare(name(b), locale.value))
})

const GROUPS: { title: () => string; openness: Openness[] }[] = [
  { title: () => t('Free/libre'), openness: ['digitalCommons', 'freeSoftware', 'openSource'] },
  { title: () => t('Non-free/libre'), openness: ['openCore', 'sourceAvailable', 'proprietary'] },
]

const groups = computed(() =>
  GROUPS.map((group) => ({
    title: group.title(),
    entries: (catalog.value ?? [])
      .filter((entry) => group.openness.includes(entry.openness))
      .sort((a, b) => a.name.localeCompare(b.name, locale.value)),
  })).filter((group) => group.entries.length),
)

// The line or the button that had the focus may be gone once the list changed
async function focusPage() {
  await nextTick()
  if (!document.activeElement || document.activeElement === document.body) heading.value?.focus()
}

function add(entry: CatalogEntry, from: Element | null) {
  return once(entry.id, async () => {
    try {
      await loadAccounts(entry)
      const others = (accounts.value[entry.id] ?? []).filter((account) => !entry.accounts.includes(account.id))
      adding.value = { entry, others, from }
    } catch (error) {
      await showError({ title: t('Silex could not read the accounts of {name}', { name: entry.name }), ...explain(error) })
    }
  })
}

/** Back to what opened it, or to the action of its card, which changes as steps are done */
async function closeDialog() {
  const from = adding.value?.from ?? settingUp.value?.from
  const id = adding.value?.entry.id ?? settingUp.value?.id
  adding.value = null
  settingUp.value = null
  await nextTick()
  const action = from?.isConnected ? from : document.querySelector(`[aria-describedby="card-${id}"]`)
  if (action instanceof HTMLElement) action.focus()
  else await focusPage()
}

async function use(entry: CatalogEntry, account: Account) {
  try {
    const now = await ask(entry, { kind: 'useAccount', account: account.id })
    toast(t('{name}: used in Silex.', { name: account.name }), 'success')
    if (now) await check(now, account)
  } catch (error) {
    await showError({ title: t('Silex could not use {name}', { name: account.name }), ...explain(error) })
  }
}

async function chose(account: Account) {
  const entry = adding.value?.entry
  await closeDialog()
  if (entry) await use(entry, account)
}

async function signedIn(found: Account[], id: string | null) {
  const entry = adding.value?.entry
  const again = adding.value?.account
  const line = adding.value?.from?.closest('.account-line')
  await closeDialog()
  if (!entry || !id) return
  accounts.value[entry.id] = found
  const account = found.find((other) => other.id === id)
  if (!account) return
  if (!again) return use(entry, account)
  await check(entry, account)
  if (!needsYou(entry, account)) toast(t('{name}: signed in.', { name: account.name }), 'success')
  // The button that had the focus is gone
  await nextTick()
  line?.querySelector<HTMLElement>('.card__more')?.focus()
}

async function stopUsing(entry: CatalogEntry, account: Account) {
  try {
    await ask(entry, { kind: 'stopUsing', account: account.id })
    delete signIns.value[accountKey(entry.id, account.id)]
    toast(t('{name}: not used in Silex anymore. It stays signed in on this computer.', { name: account.name }), 'success')
    await focusPage()
  } catch (error) {
    await showError({ title: t('Silex could not stop using {name}', { name: account.name }), ...explain(error) })
  }
}

async function signOut(entry: CatalogEntry, account: Account) {
  const confirmed = await confirm({
    title: t('Sign out of {name}?', { name: account.name }),
    message: t('{program} signs out of this account on this computer, in Silex and in your terminal. To only stop using it in Silex, choose Stop using in Silex instead.', {
      program: entry.program,
    }),
    confirmLabel: t('Sign out'),
    danger: true,
  })
  if (!confirmed) return
  try {
    accounts.value[entry.id] = await disconnectAccount(entry.id, account.id)
    await ask(entry, { kind: 'stopUsing', account: account.id })
    delete signIns.value[accountKey(entry.id, account.id)]
    toast(t('{name}: signed out.', { name: account.name }), 'success')
    await focusPage()
  } catch (error) {
    await showError({ title: t('Silex could not sign out of {name}', { name: account.name }), ...explain(error) })
  }
}

const lineKey = (line: Line) => `${line.entry.id} ${line.account?.id ?? ''}`
</script>

<template>
  <h1
    ref="heading"
    tabindex="-1"
  >
    {{ $t('Integrations') }}
  </h1>
  <p class="page__lead">
    {{ $t('Publish your websites and back them up to your own accounts. Each integration uses a program installed on this computer.') }}
  </p>

  <p
    class="visually-hidden"
    role="status"
  >
    {{ status }}
  </p>

  <div
    v-if="failed"
    class="integrations__problem"
    role="alert"
  >
    <div class="integrations__message">
      <p class="integrations__sentence">
        {{ $t('Silex could not load the integrations.') }} {{ failed.message }}
      </p>
      <pre
        v-if="failed.detail"
        class="technical-detail"
      >{{ failed.detail }}</pre>
    </div>
    <button
      type="button"
      class="button"
      @click="load"
    >
      {{ $t('Try again') }}
    </button>
  </div>

  <template v-else-if="catalog">
    <section
      v-if="lines.length"
      class="integrations__section"
      aria-labelledby="in-use"
    >
      <div class="integrations__head">
        <h2
          id="in-use"
          class="integrations__title"
        >
          {{ $t('In use on this computer') }}
        </h2>
        <p
          v-if="problems"
          class="integrations__attention"
        >
          <span
            class="integrations__dot"
            aria-hidden="true"
          />{{ $t('1 thing needs you | {count} things need you', problems) }}
        </p>
      </div>
      <ul class="account-lines">
        <AccountLine
          v-for="line in lines"
          :key="lineKey(line)"
          :entry="line.entry"
          :account="line.account"
          @install="(from) => (settingUp = { id: line.entry.id, from })"
          @sign-in-again="(from) => (adding = { entry: line.entry, account: line.account, from })"
          @check="check(line.entry, line.account!)"
          @stop-using="stopUsing(line.entry, line.account!)"
          @sign-out="signOut(line.entry, line.account!)"
        />
      </ul>
    </section>

    <section
      class="integrations__section"
      aria-labelledby="add"
    >
      <h2
        id="add"
        class="integrations__title"
      >
        {{ $t('Add to Silex') }}
      </h2>
      <div
        v-for="group in groups"
        :key="group.title"
        class="integrations__group"
      >
        <h3 class="integrations__group-title">
          {{ group.title }}
        </h3>
        <ul class="card-grid integration-cards">
          <IntegrationCard
            v-for="entry in group.entries"
            :key="entry.id"
            :entry="entry"
            :busy="busy.has(entry.id)"
            :to="`/integrations/${entry.id}`"
            @install="(from) => (settingUp = { id: entry.id, from })"
            @add="(from) => add(entry, from)"
          />
        </ul>
      </div>
      <p class="integrations__suggest">
        {{ $t('Missing a service you use?') }}
        <ExternalLink
          href="https://roadmap.silex.me/?tags=integrations"
          :name="$t('Suggest an integration')"
          arrow
        />
      </p>
    </section>
  </template>

  <StepsDialog
    v-if="settingUpEntry"
    :entry="settingUpEntry"
    @close="closeDialog"
    @add="addAfterSteps(settingUpEntry)"
  />
  <AccountDialog
    v-if="adding"
    :integration="adding.entry"
    :account="adding.account"
    :others="adding.others"
    @chose="chose"
    @done="signedIn"
  />
</template>

<style scoped>
.integrations__section {
  margin-top: var(--silex-space-6);
}

.integrations__head {
  display: flex;
  align-items: baseline;
  gap: var(--silex-space-4);
}

.integrations__title {
  margin-bottom: var(--silex-space-3);
  font-size: 16px;
}

.integrations__attention {
  display: inline-flex;
  align-items: center;
  gap: var(--silex-space-2);
  margin: 0;
  color: var(--silex-text-secondary);
}

.integrations__problem {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--silex-space-4);
}

.integrations__message {
  max-width: 60ch;
}

.integrations__sentence {
  margin: 0;
}

.integrations__group + .integrations__group {
  margin-top: var(--silex-space-4);
}

.integrations__group-title {
  margin-bottom: var(--silex-space-2);
  color: var(--silex-text-secondary);
  font-size: 14px;
  font-weight: 500;
}

.integrations__suggest {
  margin-top: var(--silex-space-4);
  color: var(--silex-text-secondary);
}

.account-lines {
  margin: 0;
  padding: 0;
  border: 1px solid var(--silex-border-color);
  border-radius: var(--silex-radius-md);
  list-style: none;
}

.integrations__dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--silex-status-error);
}

.integration-cards {
  margin: 0;
  padding: 0;
  list-style: none;
}
</style>
