<script setup lang="ts">
import type { CatalogEntry } from '../api'

defineProps<{ integration: CatalogEntry }>()
</script>

<template>
  <p class="dialog__message read-first">
    <i18n-t keypath="Before you start, read {page}: what it allows, the rules to know, and what you may not want.">
      <template #page>
        <RouterLink :to="`/integrations/${integration.id}`">
          {{ $t('about {name}', { name: integration.name }) }}
        </RouterLink>
      </template>
    </i18n-t>
  </p>
</template>

<style scoped>
.read-first {
  margin-bottom: var(--silex-space-4);
}
</style>
