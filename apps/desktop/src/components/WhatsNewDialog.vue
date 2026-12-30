<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { normalizeLocale } from "../i18n";
import { newSince } from "../lib/changelog";
import { takeUpdatedFrom } from "../lib/tauri";
import { getAppVersion } from "../lib/updater";
import AppButton from "./ui/AppButton.vue";
import AppDialog from "./ui/AppDialog.vue";
import ReleaseChanges from "./ReleaseChanges.vue";

const { t, locale } = useI18n();
const versions = ref<{ previous: string; current: string } | null>(null);
const open = ref(true);

const releases = computed(() =>
  versions.value
    ? newSince(versions.value.previous, versions.value.current, normalizeLocale(locale.value))
    : [],
);

onMounted(async () => {
  try {
    const previous = await takeUpdatedFrom();
    if (previous) versions.value = { previous, current: await getAppVersion() };
  } catch {
    // Without the news the app works the same, and Settings > Updates has them.
  }
});
</script>

<template>
  <AppDialog
    :open="open && releases.length > 0"
    :title="t('settings.updates.whatsNew.dialogTitle', { version: versions?.current })"
    :close-on-overlay="false"
    @close="open = false"
  >
    <div class="-mx-5 max-h-[46vh] space-y-4 overflow-y-auto border-y border-sep px-5 py-3" tabindex="0">
      <section v-for="release in releases" :key="release.version">
        <h3 v-if="releases.length > 1" class="mb-1.5 text-body font-semibold">
          {{ t("settings.updates.whatsNew.version", { version: release.version }) }}
        </h3>
        <ReleaseChanges :changes="release.changes" />
      </section>
    </div>
    <template #footer>
      <AppButton variant="primary" data-autofocus @click="open = false">
        {{ t("settings.updates.whatsNew.close") }}
      </AppButton>
    </template>
  </AppDialog>
</template>
