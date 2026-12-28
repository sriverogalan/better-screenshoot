<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { formatHotkey } from "../../lib/format-hotkey";
import { parseEditorShortcut } from "../../lib/editor/shortcuts";
import { hotkeyHasModifier } from "../../lib/hotkey-rules";
import { parseHotkeyEvent } from "../../lib/parse-hotkey-event";

const props = withDefaults(
  defineProps<{
    modelValue: string;
    disabled?: boolean;
    lockedLabel?: string;
    ariaLabel?: string;
    /** Only works inside the editor, so a key alone is fine. */
    editor?: boolean;
    /** ⌫ is recorded as the shortcut instead of removing it. */
    recordsBackspace?: boolean;
  }>(),
  {
    disabled: false,
    lockedLabel: undefined,
    ariaLabel: undefined,
    editor: false,
    recordsBackspace: false,
  },
);

const emit = defineEmits<{
  "update:modelValue": [value: string];
}>();

const { t } = useI18n();
const recording = ref(false);
/** Set after a key without ⌘, ⌃ or ⌥; recording continues so the user can try again. */
const needsModifier = ref(false);

const displayValue = computed(() => {
  if (props.lockedLabel) return props.lockedLabel;
  if (!props.modelValue) return t("settings.hotkeys.pressShortcut");
  return formatHotkey(props.modelValue);
});

function startRecording(event: MouseEvent) {
  if (props.disabled) return;
  // WebKit does not focus a button on click, and without focus no key arrives.
  (event.currentTarget as HTMLElement).focus();
  recording.value = true;
  needsModifier.value = false;
}

function stopRecording() {
  recording.value = false;
  needsModifier.value = false;
}

function onKeydown(event: KeyboardEvent) {
  if (!recording.value || props.disabled) return;

  const plain = !event.metaKey && !event.ctrlKey && !event.altKey;

  // Tab moves to the next control, as everywhere else. It is never recorded.
  if (event.key === "Tab" && plain) {
    stopRecording();
    return;
  }

  event.preventDefault();
  event.stopPropagation();

  if (event.key === "Escape") {
    stopRecording();
    return;
  }

  // Backspace or Delete on their own remove the shortcut.
  const erases = event.key === "Backspace" || event.key === "Delete";
  if (erases && plain && !event.shiftKey && !props.recordsBackspace) {
    emit("update:modelValue", "");
    stopRecording();
    return;
  }

  const accelerator = props.editor ? parseEditorShortcut(event) : parseHotkeyEvent(event);
  if (!accelerator) return;

  // A key without ⌘, ⌃ or ⌥ would stop working in every other app.
  if (!props.editor && !hotkeyHasModifier(accelerator)) {
    needsModifier.value = true;
    return;
  }

  emit("update:modelValue", accelerator);
  stopRecording();
}

function onBlur() {
  stopRecording();
}
</script>

<template>
  <button
    type="button"
    class="inline-flex h-[24px] min-w-[132px] shrink-0 items-center justify-center rounded-[var(--radius-control)] px-3 text-body outline-none transition-[background-color,box-shadow] duration-150 disabled:opacity-50"
    :class="
      recording
        ? 'bg-sidebar/15 text-fg shadow-[0_0_0_2px_var(--color-sidebar)]'
        : 'bg-field shadow-control enabled:hover:bg-control-hover'
    "
    :disabled="disabled"
    :aria-pressed="recording"
    :aria-label="ariaLabel"
    :title="disabled ? undefined : t('settings.hotkeys.clickToRecord')"
    @click="startRecording"
    @keydown="onKeydown"
    @blur="onBlur"
  >
    <span
      v-if="recording"
      class="flex items-center gap-1.5 text-subhead font-medium"
    >
      <span class="size-1.5 animate-pulse rounded-full bg-sidebar" aria-hidden="true" />
      <span aria-live="polite">{{
        needsModifier ? t("settings.hotkeys.needsModifier") : t("settings.hotkeys.pressKeys")
      }}</span>
    </span>
    <span
      v-else
      class="font-medium tracking-[0.12em]"
      :class="modelValue || lockedLabel ? 'text-fg' : 'tracking-normal text-fg-muted'"
    >
      {{ displayValue }}
    </span>
  </button>
</template>
