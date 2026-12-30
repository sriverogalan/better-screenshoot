<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { normalizeLocale } from "../../i18n";
import { releaseNotes } from "../../lib/changelog";
import ReleaseChanges from "../ReleaseChanges.vue";
import SettingsGroup from "../ui/SettingsGroup.vue";

const { t, locale } = useI18n();
const releases = computed(() => releaseNotes(normalizeLocale(locale.value)));
</script>

<template>
  <SettingsGroup :label="t('settings.updates.whatsNew.title')">
    <section
      v-for="release in releases"
      :key="release.version"
      class="border-t border-sep px-3 py-3 first:border-t-0"
    >
      <h3 class="mb-1.5 text-body font-semibold text-fg">
        {{ t("settings.updates.whatsNew.version", { version: release.version }) }}
      </h3>
      <ReleaseChanges :changes="release.changes" />
    </section>
  </SettingsGroup>
</template>
