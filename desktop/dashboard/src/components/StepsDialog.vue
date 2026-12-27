<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, useId, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import ExternalLink from './ExternalLink.vue'
import type { CatalogEntry, Step } from '../api'
import { busy, checkAgain, install, installFailed, installing, openedElsewhere, ready, stepKey, stepStatus } from '../integrations'

const props = defineProps<{
  entry: CatalogEntry
}>()

const emit = defineEmits<{
  close: []
  add: []
}>()

/** Often enough to see an install end soon after it does, seldom enough for the shell Silex asks the PATH of */
const LOOK_AGAIN_EVERY = 5000

const { t } = useI18n()
const element = useTemplateRef<HTMLDialogElement>('element')
const titleId = useId()

const key = (step: Step) => stepKey(props.entry, step.id)
const running = (step: Step) => installing.value.has(key(step))
const failure = (step: Step) => installFailed.value[key(step)]
const elsewhere = (step: Step) => openedElsewhere.value.has(key(step))

let lookingAgain: number | undefined

onMounted(() => {
  element.value?.showModal()
  // What the user installs outside of Silex shows up without a button to ask for it
  lookingAgain = window.setInterval(async () => {
    if (ready(props.entry) || busy.value.has(props.entry.id) || props.entry.steps.some(running)) return
    if (!(await checkAgain(props.entry))) window.clearInterval(lookingAgain)
  }, LOOK_AGAIN_EVERY)
})

onBeforeUnmount(() => window.clearInterval(lookingAgain))

function tone(step: Step) {
  if (step.state === 'done') return 'ok'
  return running(step) || elsewhere(step) ? 'unknown' : 'problem'
}

function state(step: Step) {
  if (step.state === 'done') return t('Installed')
  if (running(step)) return t('Installing…')
  if (elsewhere(step)) return step.action.kind === 'install' ? t('Open in another window') : t('Open in your browser')
  return stepStatus(step).label
}

// The button of a step goes once it is done, and the one at the bottom changes once all are
watch(
  () => props.entry.steps.map((step) => step.state).join(),
  async () => {
    await nextTick()
    const dialog = element.value
    if (!dialog || dialog.contains(document.activeElement)) return
    const next = dialog.querySelector<HTMLElement>('.steps__actions :is(button, a)') ?? dialog.querySelector<HTMLElement>('.dialog__actions .button--primary')
    next?.focus()
  },
)
</script>

<template>
  <dialog
    ref="element"
    class="dialog"
    :aria-labelledby="titleId"
    @cancel.prevent="emit('close')"
  >
    <h2
      :id="titleId"
      class="dialog__title"
    >
      {{ t('Install {name}', { name: entry.name }) }}
    </h2>
    <ul class="steps">
      <li
        v-for="step in entry.steps"
        :key="step.id"
        class="steps__item"
      >
        <p class="steps__head">
          <span class="steps__name">{{ step.name }}</span>
          <span
            class="steps__state"
            role="status"
          >
            <span
              class="steps__dot"
              :class="`steps__dot--${tone(step)}`"
              aria-hidden="true"
            />{{ state(step) }}
          </span>
        </p>
        <p
          v-if="step.state === 'tooOld' || step.state === 'broken'"
          class="steps__detail"
        >
          {{ stepStatus(step).detail }}
        </p>
        <p class="steps__text">
          {{ t(step.text) }}
          <ExternalLink
            v-if="step.about"
            :href="step.about"
            :name="t('Learn more about {name}', { name: step.name })"
          >
            {{ t('Learn more') }} <span aria-hidden="true">↗</span>
          </ExternalLink>
        </p>
        <template v-if="step.state !== 'done'">
          <div class="steps__actions">
            <button
              v-if="step.action.kind === 'install'"
              type="button"
              class="button button--primary"
              :aria-disabled="running(step)"
              @click="!running(step) && install(entry, step.id)"
            >
              {{ failure(step) ? t('Try again') : t('Install') }}
            </button>
            <ExternalLink
              v-else
              class="button button--primary"
              :href="step.action.url"
              :name="t('Open the download page')"
              arrow
              @click="openedElsewhere.add(key(step))"
            />
          </div>
          <template v-if="failure(step)">
            <p
              class="field__problem"
              role="alert"
            >
              {{ t('Silex could not install {name}.', { name: step.name }) }} {{ failure(step)!.message }}
              <ExternalLink
                :href="step.manual"
                :name="t('How to install {program}', { program: step.name })"
                arrow
              />
            </p>
            <details v-if="failure(step)!.detail">
              <summary>{{ t('Technical details') }}</summary>
              <pre class="technical-detail">{{ failure(step)!.detail }}</pre>
            </details>
          </template>
        </template>
      </li>
    </ul>
    <div class="dialog__actions">
      <button
        type="button"
        class="button"
        @click="emit('close')"
      >
        {{ t('Cancel') }}
      </button>
      <button
        v-if="ready(entry)"
        type="button"
        class="button button--primary"
        @click="emit('add')"
      >
        {{ entry.accountForm ? `${t(entry.accountForm.title)}…` : t('Add an account…') }}
      </button>
    </div>
  </dialog>
</template>

<style scoped>
.steps {
  margin: 0;
  padding: 0;
  list-style: none;
}

.steps__item + .steps__item {
  margin-top: var(--silex-space-4);
  padding-top: var(--silex-space-4);
  border-top: 1px solid var(--silex-border-color);
}

.steps__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--silex-space-2);
  margin: 0;
}

.steps__name {
  font-weight: 500;
}

.steps__state {
  display: flex;
  align-items: center;
  gap: var(--silex-space-2);
  color: var(--silex-text-secondary);
}

.steps__dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
}

.steps__dot--ok {
  background: var(--silex-status-success);
}

.steps__dot--problem {
  background: var(--silex-status-error);
}

.steps__dot--unknown {
  background: var(--silex-text-secondary);
}

.steps__detail {
  margin: var(--silex-space-1) 0 0;
  color: var(--silex-text-secondary);
  font-size: 12px;
}

.steps__text {
  margin: var(--silex-space-1) 0 0;
  color: var(--silex-text-secondary);
}

.steps__actions {
  margin-top: var(--silex-space-2);
}

[aria-disabled='true'] {
  opacity: 0.6;
  cursor: progress;
}
</style>
