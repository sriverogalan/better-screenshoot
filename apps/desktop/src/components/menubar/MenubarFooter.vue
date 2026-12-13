<script setup lang="ts">
import { useI18n } from "vue-i18n";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { invoke } from "@tauri-apps/api/core";
import { exit } from "@tauri-apps/plugin-process";

const { t } = useI18n();

async function navigateTo(route: string) {
  await invoke("open_main_route", { route });
  await getCurrentWindow().hide();
}

async function quitApp() {
  await exit(0);
}

const itemClass =
  "group flex h-7 w-full items-center justify-between rounded-md px-2 text-body text-fg outline-none hover:bg-sidebar hover:text-rail-fg focus-visible:bg-sidebar focus-visible:text-rail-fg";
const shortcutClass =
  "text-caption tabular-nums tracking-wide text-fg-muted group-hover:text-rail-fg/70 group-focus-visible:text-rail-fg/70";
</script>

<template>
  <div class="flex flex-col px-[5px] pb-[5px]">
    <div class="mx-2 mb-[5px] h-px bg-sep" role="separator" />

    <button type="button" :class="itemClass" @click="navigateTo('/history')">
      <span>{{ t("menubar.history") }}</span>
      <kbd :class="shortcutClass">⌘⇧H</kbd>
    </button>

    <button type="button" :class="itemClass" @click="navigateTo('/settings')">
      <span>{{ t("menubar.settings") }}</span>
      <kbd :class="shortcutClass">⌘,</kbd>
    </button>

    <div class="mx-2 my-[5px] h-px bg-sep" role="separator" />

    <button type="button" :class="itemClass" @click="quitApp">
      <span>{{ t("menubar.quit") }}</span>
    </button>
  </div>
</template>
