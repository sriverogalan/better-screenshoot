<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { IconCheck, IconLoader2, IconQrcode, IconTextScan2 } from "@tabler/icons-vue";
import { initLocaleFromSettings, normalizeLocale } from "../i18n";
import { useSettingsStore } from "../stores/settings";
import { noticeReady, noticeState, type Notice } from "../lib/tauri";

const { t } = useI18n();
const settingsStore = useSettingsStore();
const notice = ref<Notice | null>(null);
let unlisten: UnlistenFn | null = null;

const ICONS = {
  reading: IconLoader2,
  text: IconCheck,
  code: IconQrcode,
  nothing: IconTextScan2,
  captured: IconCheck,
  copied: IconCheck,
  saved: IconCheck,
};

const preview = computed(() =>
  notice.value && "preview" in notice.value ? notice.value.preview : null,
);

onMounted(async () => {
  document.documentElement.classList.add("notice-mode");
  unlisten = await listen<Notice>("notice-changed", (event) => {
    notice.value = event.payload;
  });
  // The window waits for this page, so the message is never seen in another language first.
  await settingsStore.load();
  initLocaleFromSettings(normalizeLocale(settingsStore.settings.locale));
  // Asked for last: a change before this line is already in the answer.
  notice.value = await noticeState();
  await nextTick();
  await noticeReady();
});

onUnmounted(() => {
  document.documentElement.classList.remove("notice-mode");
  unlisten?.();
});
</script>

<template>
  <div class="flex h-full items-center justify-center p-2.5" role="status">
    <div v-if="notice" class="notice flex max-w-full items-center gap-3 rounded-2xl px-4 py-2.5 text-white">
      <component
        :is="ICONS[notice.kind]"
        class="size-5 shrink-0 text-[#E8B931]"
        :class="{ 'motion-safe:animate-spin': notice.kind === 'reading' }"
        stroke-width="2"
        aria-hidden="true"
      />
      <div class="min-w-0">
        <p class="truncate text-body font-semibold">{{ t(`notice.${notice.kind}`) }}</p>
        <p v-if="preview" class="truncate text-subhead text-white/75" data-test="preview">{{ preview }}</p>
      </div>
    </div>
  </div>
</template>

<style scoped>
.notice {
  background: rgba(20, 24, 28, 0.9);
  box-shadow:
    0 2px 8px rgba(0, 0, 0, 0.3),
    0 0 0 1px rgba(255, 255, 255, 0.08);
}
</style>
