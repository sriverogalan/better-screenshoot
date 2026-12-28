<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, type Component } from "vue";
import { useI18n } from "vue-i18n";
import { startDrag } from "@crabnebula/tauri-plugin-drag";
import { IconCheck, IconCopy, IconDeviceFloppy, IconPencil, IconPin, IconX } from "@tabler/icons-vue";
import { useFileDrag } from "../composables/useFileDrag";
import { describeError } from "../i18n/resolveError";
import {
  captureFileSrc,
  closeThumbnail,
  copyCaptureFile,
  editThumbnail,
  pinCapture,
  saveThumbnail,
  takeKeyboard,
  thumbnailReady,
  thumbnailState,
  type ThumbnailState,
} from "../lib/tauri";

/** Long enough to read "Copied" before the thumbnail goes. */
const DONE_MS = 700;

const { t } = useI18n();
const state = ref<ThumbnailState | null>(null);
const busy = ref(false);
const done = ref<"copy" | "save" | null>(null);
const error = ref<string | null>(null);
let doneTimer: number | null = null;

interface Action {
  id: "copy" | "save" | "edit" | "pin";
  icon: Component;
  label: string;
  run: () => Promise<void>;
}

const actions = computed<Action[]>(() => {
  const all: Action[] = [
    {
      id: "copy",
      icon: done.value === "copy" ? IconCheck : IconCopy,
      label: t(done.value === "copy" ? "thumbnail.copied" : "thumbnail.copy"),
      run: copy,
    },
    {
      id: "save",
      icon: done.value === "save" ? IconCheck : IconDeviceFloppy,
      label: t(done.value === "save" ? "thumbnail.saved" : "thumbnail.save"),
      run: save,
    },
    { id: "edit", icon: IconPencil, label: t("thumbnail.edit"), run: editThumbnail },
    { id: "pin", icon: IconPin, label: t("thumbnail.pin"), run: pin },
  ];
  // Captures saved automatically have nothing left to save.
  const canSave = !state.value?.capture.in_library || done.value === "save";
  return all.filter((action) => action.id !== "save" || canSave);
});

/** One action at a time. A failure stays in view, and the capture with it. */
async function run(action: () => Promise<void>) {
  if (busy.value || !state.value) return;
  busy.value = true;
  error.value = null;
  try {
    await action();
  } catch (err) {
    error.value = describeError(t, err, "errors.completeActionFailed");
  } finally {
    busy.value = false;
  }
}

function finish(what: "copy" | "save") {
  done.value = what;
  if (doneTimer !== null) window.clearTimeout(doneTimer);
  doneTimer = window.setTimeout(() => void closeThumbnail(), DONE_MS);
}

async function copy() {
  await copyCaptureFile(state.value!.capture.file_path);
  finish("copy");
}

async function save() {
  const saved = await saveThumbnail();
  if (saved) state.value = saved;
  finish("save");
}

async function pin() {
  await pinCapture(state.value!.capture.file_path);
  await closeThumbnail();
}

const dragListeners = useFileDrag(() => {
  void run(async () => {
    const { capture, drag_icon } = state.value!;
    await startDrag({ item: [capture.file_path], icon: drag_icon }, ({ result }) => {
      if (result === "Dropped") void closeThumbnail();
    });
  });
});

function onKeydown(event: KeyboardEvent) {
  if (event.key === "Escape") void closeThumbnail();
}

onMounted(async () => {
  document.documentElement.classList.add("thumbnail-mode");
  window.addEventListener("keydown", onKeydown);
  // Captured: Tauri stops the event on drag regions before it gets back here.
  window.addEventListener("mousedown", takeKeyboard, true);
  state.value = await thumbnailState();
});

onUnmounted(() => {
  document.documentElement.classList.remove("thumbnail-mode");
  window.removeEventListener("keydown", onKeydown);
  window.removeEventListener("mousedown", takeKeyboard, true);
  if (doneTimer !== null) window.clearTimeout(doneTimer);
});
</script>

<template>
  <div
    v-if="state"
    class="flex h-full flex-col overflow-hidden rounded-xl border border-sep bg-elev text-fg"
  >
    <div class="relative min-h-0 flex-1 bg-win">
      <div
        class="h-full w-full cursor-grab p-1.5"
        data-test="drag"
        :title="t('thumbnail.dragHint')"
        v-on="dragListeners"
      >
        <img
          :src="captureFileSrc(state.capture.file_path)"
          :alt="t('history.captureAlt', { id: state.capture.id })"
          class="h-full w-full object-contain"
          draggable="false"
          @load="thumbnailReady"
          @error="thumbnailReady"
        />
      </div>
      <button
        type="button"
        class="absolute right-1.5 top-1.5 flex size-6 items-center justify-center rounded-full bg-ink/70 text-white hover:bg-danger"
        :aria-label="t('thumbnail.close')"
        :title="t('thumbnail.close')"
        data-test="close"
        @click="closeThumbnail"
      >
        <IconX class="size-3.5" stroke-width="2.25" aria-hidden="true" />
      </button>
      <p
        v-if="error"
        role="alert"
        class="absolute inset-x-1.5 bottom-1.5 line-clamp-3 rounded-md bg-elev px-2 py-1 text-caption text-danger"
      >
        {{ error }}
      </p>
    </div>
    <div class="flex shrink-0 border-t border-sep p-1">
      <button
        v-for="action in actions"
        :key="action.id"
        type="button"
        class="flex h-10 min-w-0 flex-1 flex-col items-center justify-center gap-0.5 rounded-md px-0.5 hover:bg-hover"
        :data-test="action.id"
        :title="action.label"
        :disabled="busy"
        @click="run(action.run)"
      >
        <component :is="action.icon" class="size-4 shrink-0" stroke-width="1.75" aria-hidden="true" />
        <span class="max-w-full truncate text-[10px] leading-3">{{ action.label }}</span>
      </button>
    </div>
  </div>
</template>
