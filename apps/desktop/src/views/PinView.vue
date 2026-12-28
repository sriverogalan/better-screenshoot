<script setup lang="ts">
import { computed, onMounted, onUnmounted } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute } from "vue-router";
import { convertFileSrc } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { IconX } from "@tabler/icons-vue";
import { closePinWindow, takeKeyboard } from "../lib/tauri";

const { t } = useI18n();
const route = useRoute();

const source = computed(() => {
  const raw = route.query.src;
  const value = Array.isArray(raw) ? raw[0] : raw;
  return typeof value === "string" && value ? value : null;
});

const imageSrc = computed(() => (source.value ? convertFileSrc(source.value) : ""));

async function close() {
  await closePinWindow(getCurrentWindow().label);
}

function onKeyDown(event: KeyboardEvent) {
  if (event.key === "Escape") {
    void close();
  }
}

onMounted(() => {
  document.documentElement.classList.add("pin-mode");
  window.addEventListener("keydown", onKeyDown);
  // Captured: Tauri stops the event on drag regions before it gets back here.
  window.addEventListener("mousedown", takeKeyboard, true);
});

onUnmounted(() => {
  document.documentElement.classList.remove("pin-mode");
  window.removeEventListener("keydown", onKeyDown);
  window.removeEventListener("mousedown", takeKeyboard, true);
});
</script>

<template>
  <div class="pin-surface group relative h-full w-full overflow-hidden">
    <img
      v-if="imageSrc"
      :src="imageSrc"
      alt=""
      data-tauri-drag-region
      class="h-full w-full object-contain"
      draggable="false"
    />
    <button
      type="button"
      class="absolute right-1.5 top-1.5 flex size-6 items-center justify-center rounded-full bg-ink/70 text-white opacity-0 transition-opacity hover:bg-danger focus-visible:opacity-100 group-hover:opacity-100"
      :aria-label="t('pin.close')"
      @click="close"
    >
      <IconX class="size-3.5" stroke-width="2.25" />
    </button>
  </div>
</template>

<style scoped>
.pin-surface {
  border-radius: 12px;
  box-shadow:
    0 18px 40px rgba(0, 0, 0, 0.32),
    0 0 0 1px rgba(0, 0, 0, 0.12);
}

.pin-surface img {
  -webkit-user-drag: none;
  user-select: none;
}
</style>
