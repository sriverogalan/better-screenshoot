<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import {
  IconArrowBackUp,
  IconArrowForwardUp,
  IconArrowRight,
  IconBlur,
  IconCrop,
  IconHighlight,
  IconPencil,
  IconPointer,
  IconRectangle,
  IconStack2,
  IconTypography,
} from "@tabler/icons-vue";
import type { Tool } from "../../lib/editor/types";

defineProps<{
  activeTool: Tool;
  canUndo: boolean;
  canRedo: boolean;
}>();

const emit = defineEmits<{
  "update:activeTool": [tool: Tool];
  undo: [];
  redo: [];
}>();

const { t } = useI18n();

const tools = computed(() => [
  { id: "select" as const, label: t("editor.tools.select"), icon: IconPointer, shortcut: "V" },
  { id: "arrow" as const, label: t("editor.tools.arrow"), icon: IconArrowRight, shortcut: "A" },
  { id: "rect" as const, label: t("editor.tools.rect"), icon: IconRectangle, shortcut: "R" },
  { id: "step" as const, label: t("editor.tools.step"), icon: IconStack2, shortcut: "N" },
  { id: "text" as const, label: t("editor.tools.text"), icon: IconTypography, shortcut: "T" },
  { id: "highlight" as const, label: t("editor.tools.highlight"), icon: IconHighlight, shortcut: "H" },
  { id: "pen" as const, label: t("editor.tools.pen"), icon: IconPencil, shortcut: "P" },
  { id: "blur" as const, label: t("editor.tools.blur"), icon: IconBlur, shortcut: "B" },
  { id: "crop" as const, label: t("editor.tools.crop"), icon: IconCrop, shortcut: "C" },
]);
</script>

<template>
  <div class="flex flex-col gap-1" role="toolbar" :aria-label="t('editor.title')">
    <button
      v-for="tool in tools"
      :key="tool.id"
      type="button"
      class="flex h-8 items-center gap-2 rounded-lg px-2 text-left"
      :class="
        activeTool === tool.id
          ? 'bg-[#F7F6F2] font-semibold text-ink'
          : 'text-rail-fg hover:bg-white/10'
      "
      :aria-label="`${tool.label} (${tool.shortcut})`"
      :aria-pressed="activeTool === tool.id"
      @click="emit('update:activeTool', tool.id)"
    >
      <component :is="tool.icon" class="size-4 shrink-0" stroke-width="1.75" />
      <span class="min-w-0 flex-1 truncate text-caption">{{ tool.label }}</span>
      <kbd class="text-caption tabular-nums opacity-70">{{ tool.shortcut }}</kbd>
    </button>

    <div class="mt-3 flex gap-1">
      <button
        type="button"
        class="flex h-8 flex-1 items-center justify-center rounded-lg text-rail-fg hover:bg-white/10 disabled:opacity-30"
        :disabled="!canUndo"
        :aria-label="t('editor.undo')"
        @click="emit('undo')"
      >
        <IconArrowBackUp class="size-4" stroke-width="1.75" />
      </button>
      <button
        type="button"
        class="flex h-8 flex-1 items-center justify-center rounded-lg text-rail-fg hover:bg-white/10 disabled:opacity-30"
        :disabled="!canRedo"
        :aria-label="t('editor.redo')"
        @click="emit('redo')"
      >
        <IconArrowForwardUp class="size-4" stroke-width="1.75" />
      </button>
    </div>
  </div>
</template>
