<script setup lang="ts">
import { useI18n } from "vue-i18n";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useAnnouncedUpdate } from "../../composables/useUpdateAnnouncement";

const { t } = useI18n();
/** Found by the library window; the panel never checks by itself. */
const version = useAnnouncedUpdate();

async function openUpdates() {
  await invoke("open_main_route", { route: "/settings/updates" });
  await getCurrentWindow().hide();
}
</script>

<template>
  <div v-if="version" class="px-[5px]">
    <button
      type="button"
      class="flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-body text-fg outline-none hover:bg-sidebar hover:text-rail-fg focus-visible:bg-sidebar focus-visible:text-rail-fg"
      @click="openUpdates"
    >
      <span class="size-2 shrink-0 rounded-full bg-accent" aria-hidden="true" />
      <span class="min-w-0 flex-1 truncate">{{ t("menubar.updateAvailable", { version }) }}</span>
    </button>
  </div>
</template>
