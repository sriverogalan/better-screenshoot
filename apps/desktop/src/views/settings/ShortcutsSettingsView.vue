<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { useSettingsStore } from "../../stores/settings";
import SettingsPage from "../../components/settings/SettingsPage.vue";
import HotkeysSettingsSection from "../../components/settings/HotkeysSettingsSection.vue";
import EditorShortcutsSection from "../../components/settings/EditorShortcutsSection.vue";
import AppSegmentedControl from "../../components/ui/AppSegmentedControl.vue";

const { t } = useI18n();
const settingsStore = useSettingsStore();
const isReplaceMode = computed(
  () => settingsStore.settings.system_capture_mode === "replace_system",
);

const scope = ref("global");
const scopes = computed(() => [
  { value: "global", label: t("settings.editorShortcuts.globalTab") },
  { value: "editor", label: t("settings.editorShortcuts.editorTab") },
]);
</script>

<template>
  <SettingsPage>
    <AppSegmentedControl
      v-model="scope"
      :options="scopes"
      role="group"
      :aria-label="t('settings.editorShortcuts.scope')"
    />
    <HotkeysSettingsSection v-if="scope === 'global'" :is-replace-mode="isReplaceMode" />
    <EditorShortcutsSection v-else />
  </SettingsPage>
</template>
