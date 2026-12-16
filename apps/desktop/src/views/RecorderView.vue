<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { IconCheck, IconPlayerRecordFilled, IconPlayerStopFilled, IconX } from "@tabler/icons-vue";
import {
  recorderAdvance,
  recorderCancel,
  recorderState,
  type RecorderProgress,
} from "../lib/tauri";

/** Controls shown next to the region while a GIF or a scrolling page is recorded. */
const { t, locale } = useI18n();
const progress = ref<RecorderProgress | null>(null);

function clock(ms: number): string {
  const seconds = Math.floor(ms / 1000);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}

const status = computed(() => {
  const current = progress.value;
  if (!current) return "";
  if (current.phase === "finishing") return t("recorder.finishing");
  if (current.kind === "gif") {
    return current.phase === "ready"
      ? t("recorder.gifReady")
      : `${clock(current.elapsedMs)} / ${clock(current.maxMs)}`;
  }
  if (current.lost) return t("recorder.scrollLost");
  return current.height > 0 && current.elapsedMs > 1500
    ? t("recorder.scrollProgress", { height: current.height.toLocaleString(locale.value) })
    : t("recorder.scrollHint");
});

const action = computed(() => {
  const current = progress.value;
  if (!current || current.phase === "finishing") return null;
  if (current.kind === "scroll") return { label: t("recorder.done"), icon: IconCheck };
  return current.phase === "ready"
    ? { label: t("recorder.start"), icon: IconPlayerRecordFilled }
    : { label: t("recorder.stop"), icon: IconPlayerStopFilled };
});

function onKeyDown(event: KeyboardEvent) {
  if (event.key === "Escape") void recorderCancel();
}

let unlisten: UnlistenFn | undefined;

onMounted(async () => {
  document.documentElement.classList.add("overlay-mode");
  window.addEventListener("keydown", onKeyDown);
  unlisten = await listen<RecorderProgress>("recorder-progress", (event) => {
    progress.value = event.payload;
  });
  progress.value ??= await recorderState();
});

onUnmounted(() => {
  document.documentElement.classList.remove("overlay-mode");
  window.removeEventListener("keydown", onKeyDown);
  unlisten?.();
});
</script>

<template>
  <div class="flex h-full w-full items-center p-1.5">
    <div
      class="flex h-full w-full items-center gap-2.5 rounded-xl border border-white/15 bg-[#14181C] pl-3.5 pr-2 text-[#F7F6F2]"
    >
      <span
        v-if="progress?.phase === 'finishing'"
        class="size-3 shrink-0 animate-spin rounded-full border-2 border-white/25 border-t-white"
        aria-hidden="true"
      />
      <span
        v-else
        class="size-2.5 shrink-0 rounded-full"
        :class="
          progress?.phase === 'recording'
            ? progress.lost
              ? 'bg-[#E8B931]'
              : 'animate-pulse bg-[#ff6b61]'
            : 'bg-white/35'
        "
        aria-hidden="true"
      />
      <p
        class="min-w-0 flex-1 text-subhead font-medium leading-tight tabular-nums"
        :class="progress?.lost ? 'text-[#E8B931]' : undefined"
        role="status"
      >
        {{ status }}
      </p>
      <button
        v-if="action"
        type="button"
        class="flex h-8 shrink-0 items-center gap-1.5 rounded-lg bg-[#E8B931] px-3 text-body font-semibold text-[#14181C] hover:brightness-95"
        @click="recorderAdvance"
      >
        <component :is="action.icon" class="size-3.5" stroke-width="2.5" />
        {{ action.label }}
      </button>
      <button
        v-if="action"
        type="button"
        class="flex size-8 shrink-0 items-center justify-center rounded-lg text-white/70 hover:bg-white/10 hover:text-white"
        :title="t('common.cancel')"
        :aria-label="t('common.cancel')"
        @click="recorderCancel"
      >
        <IconX class="size-4" stroke-width="2" />
      </button>
    </div>
  </div>
</template>
