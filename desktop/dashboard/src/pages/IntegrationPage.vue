<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRoute } from 'vue-router'
import { explain } from '../api'
import {
  ANTI_FEATURES,
  DEFINITIONS,
  TAGS,
  catalog,
  loadIntegrations,
  ready,
} from '../integrations'
import ExternalLink from '../components/ExternalLink.vue'

const route = useRoute()
const entry = computed(() => catalog.value?.find((other) => other.id === route.params.integration))
const STATE_DOCS = 'https://documentation.ouvert.numerique.gouv.fr/ressources/'
const failed = ref<ReturnType<typeof explain> | null>(null)

async function load() {
  failed.value = null
  try {
    await loadIntegrations()
  } catch (error) {
    failed.value = explain(error)
  }
}

onMounted(() => {
  if (!catalog.value) load()
})
</script>

<template>
  <RouterLink
    to="/integrations"
    class="integration__back"
  >
    <span aria-hidden="true">←</span> {{ $t('Integrations') }}
  </RouterLink>
  <div class="integration__head">
    <span
      v-if="entry"
      class="tile tile--large logo"
      aria-hidden="true"
      v-html="entry.icon"
    />
    <h1 tabindex="-1">
      {{ entry?.name ?? $t('Integrations') }}
    </h1>
  </div>
  <div
    v-if="failed"
    role="alert"
  >
    <p class="page__lead">
      {{ $t('Silex could not load the integrations.') }}
    </p>
    <button
      type="button"
      class="button"
      @click="load"
    >
      {{ $t('Try again') }}
    </button>
  </div>
  <p
    v-else-if="!catalog"
    role="status"
    class="page__lead"
  >
    {{ $t('Loading the integrations…') }}
  </p>
  <p
    v-else-if="!entry"
    class="page__lead"
  >
    {{ $t('Silex has no integration named {program}.', { program: route.params.integration }) }}
  </p>
  <template v-else>
    <p class="page__lead integration__summary">
      {{ $t(entry.summary) }}
      <ExternalLink
        v-if="entry.rulesUrl"
        :href="entry.rulesUrl"
        :name="$t('Read the rules')"
        arrow
      />
    </p>
    <ul
      v-if="entry.tags.length"
      class="integration__tags"
      :aria-label="$t('Tags')"
    >
      <li
        v-for="tag in entry.tags"
        :key="tag"
      >
        {{ TAGS[tag]() }}
      </li>
    </ul>
    <template v-if="entry.antiFeatures.length">
      <h2>{{ $t('What you may not want') }}</h2>
      <ul>
        <li
          v-for="anti in entry.antiFeatures"
          :key="anti"
        >
          {{ ANTI_FEATURES[anti]() }}
        </li>
      </ul>
    </template>
    <template v-if="!entry.runsHere">
      <p>{{ $t('Not available on this system') }}</p>
    </template>
    <p v-else>
      <RouterLink
        class="button"
        :to="{ path: '/integrations', query: { setUp: entry.id } }"
      >
        {{ !ready(entry) ? $t('Install…') : entry.accountForm ? `${$t(entry.accountForm.title)}…` : $t('Add an account…') }}
      </RouterLink>
    </p>
    <h2>{{ $t('How open is it?') }}</h2>
    <p class="scale__order">
      {{ $t('From the most open (1) to the most closed (6)') }}
    </p>
    <ol class="scale">
      <li
        v-for="(define, type, index) in DEFINITIONS"
        :key="type"
        :aria-current="type === entry.openness ? 'true' : undefined"
      >
        <span class="scale__level">{{ index + 1 }}</span>
        <span
          v-if="type === entry.openness"
          class="scale__here"
        >{{ $t('{name} is here', { name: entry.name }) }}</span>
        <strong>{{ define().split(/(?<=:)/)[0] }}</strong>{{ define().split(/(?<=:)/).slice(1).join('') }}
      </li>
    </ol>
    <p class="scale__order">
      {{ $t('Silex’s own scale.') }}
      <ExternalLink
        :href="STATE_DOCS + (entry.openness === 'openCore' ? 'les-modèles-économiques-du-numérique-ouvert/' : 'glossaire/')"
        :name="$t('Definitions 1 to 4 draw on French government documentation (in French)')"
        arrow
      />
    </p>
  </template>
</template>

<style scoped>
.integration__back {
  display: inline-block;
  margin-bottom: var(--silex-space-2);
  color: var(--silex-text-secondary);
  text-decoration: none;
}

.integration__back:hover {
  color: var(--silex-text-primary);
}

.integration__head {
  display: flex;
  align-items: center;
  gap: var(--silex-space-3);
}

.integration__summary {
  white-space: pre-line;
}

.scale {
  max-width: calc(2 * 280px + var(--silex-space-6));
  padding: 0;
  list-style: none;
  color: var(--silex-text-secondary);
}

.scale li {
  position: relative;
  min-height: 24px;
  padding: 0 0 var(--silex-space-3) 40px;
  text-wrap: pretty;
}

.scale__level {
  position: absolute;
  top: -2px;
  left: 0;
  box-sizing: border-box;
  width: 24px;
  height: 24px;
  border: 2px solid var(--silex-text-secondary);
  border-radius: 50%;
  font-size: 12px;
  font-weight: 500;
  line-height: 20px;
  text-align: center;
}

.scale li:not(:last-child)::after {
  content: '';
  position: absolute;
  top: 22px;
  bottom: 2px;
  left: 11px;
  width: 2px;
  background: var(--silex-text-secondary);
  opacity: 0.35;
}

.scale [aria-current] {
  color: var(--silex-text-primary);
}

.scale [aria-current] .scale__level {
  border-color: var(--silex-text-primary);
  background: var(--silex-text-primary);
  color: var(--silex-bg-darker);
}

.scale strong,
.scale__here {
  font-weight: 500;
}

.scale__here {
  display: block;
}

.scale__order {
  color: var(--silex-text-secondary);
}

.integration__tags {
  display: flex;
  gap: var(--silex-space-1);
  padding: 0;
  list-style: none;
}

.integration__tags li {
  padding: 2px var(--silex-space-2);
  border-radius: 999px;
  background: var(--silex-badge-bg);
  color: var(--silex-badge-text);
  font-size: 12px;
}

h2 {
  margin-top: var(--silex-space-6);
  font-size: 16px;
}
</style>
