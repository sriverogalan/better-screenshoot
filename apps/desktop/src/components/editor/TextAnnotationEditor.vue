<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import type { Annotation, DisplayLayout, TextEditorState } from "../../lib/editor/types";
import {
  TEXT_FONT_FAMILY,
  TEXT_FONT_WEIGHT,
  TEXT_HALO_RATIO,
  TEXT_LINE_HEIGHT,
} from "../../lib/editor/types";
import { measureTextBlock, textHaloColor } from "../../lib/editor/utils";

const { t } = useI18n();

const props = defineProps<{
  editor: TextEditorState;
  annotation: Annotation;
  layout: DisplayLayout;
}>();

const emit = defineEmits<{
  update: [value: string];
  commit: [];
}>();

const textareaRef = ref<HTMLTextAreaElement | null>(null);

/** Same font, size and place as the canvas text, so nothing moves when editing ends. */
const style = computed(() => {
  const { scale, offsetX, offsetY, sourceX, sourceY } = props.layout;
  const { x, y, stroke } = props.annotation;
  const fontSize = props.annotation.fontSize * scale;
  const text = props.editor.value || t("editor.textPlaceholder");
  const { width, height } = measureTextBlock(text, fontSize);

  return {
    left: `${offsetX + (x - sourceX) * scale}px`,
    top: `${offsetY + (y - sourceY) * scale}px`,
    // Room for the caret and for the letter being typed.
    width: `${width + fontSize}px`,
    height: `${height}px`,
    fontFamily: TEXT_FONT_FAMILY,
    fontWeight: TEXT_FONT_WEIGHT,
    fontSize: `${fontSize}px`,
    lineHeight: TEXT_LINE_HEIGHT,
    color: stroke,
    caretColor: stroke,
    WebkitTextStroke: props.editor.value
      ? `${fontSize * TEXT_HALO_RATIO}px ${textHaloColor(stroke)}`
      : undefined,
  };
});

onMounted(async () => {
  await nextTick();
  const el = textareaRef.value;
  el?.focus();
  el?.select();
});

function onBlur() {
  // Switching to another app blurs the field too, but it is still the active one and
  // gets the focus back later. The text must survive that.
  if (document.activeElement === textareaRef.value) return;
  emit("commit");
}

function onKeydown(event: KeyboardEvent) {
  const finish = event.key === "Escape" || (event.key === "Enter" && !event.shiftKey);
  // Enter also accepts a composed character; that is not the end of the text.
  if (!finish || event.isComposing) return;
  event.preventDefault();
  event.stopPropagation();
  emit("commit");
}
</script>

<template>
  <textarea
    ref="textareaRef"
    :value="editor.value"
    rows="1"
    wrap="off"
    spellcheck="false"
    autocomplete="off"
    class="text-annotation absolute z-20 m-0 resize-none overflow-hidden border-0 bg-transparent p-0"
    :style="style"
    :placeholder="t('editor.textPlaceholder')"
    :aria-label="t('editor.editAnnotationText')"
    @input="emit('update', ($event.target as HTMLTextAreaElement).value)"
    @blur="onBlur"
    @mousedown.stop
    @keydown="onKeydown"
  />
</template>

<style scoped>
.text-annotation {
  paint-order: stroke fill;
  outline: 1.5px dashed #e8b931;
  outline-offset: 5px;
}

.text-annotation::placeholder {
  color: currentcolor;
  opacity: 0.55;
}
</style>
