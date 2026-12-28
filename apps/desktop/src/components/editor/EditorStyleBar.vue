<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { IconCheck } from "@tabler/icons-vue";
import type { EditorStyle, Tool } from "../../lib/editor/types";
import { COLOR_PRESETS, TOOL_SIZE, type SizeKey } from "../../lib/editor/types";
import { isLightColor } from "../../lib/editor/utils";
import AppTooltip from "../ui/AppTooltip.vue";
import EditorSizePicker from "./EditorSizePicker.vue";

const props = defineProps<{
  style: EditorStyle;
  activeTool: Tool;
  selectedTool: Tool | null;
}>();

const emit = defineEmits<{
  "update:stroke": [value: string];
  "update:size": [name: SizeKey, value: number];
  "update:blurMode": [value: "pixelate" | "blur"];
}>();

const { t } = useI18n();

const effectiveTool = computed(
  () => props.selectedTool ?? props.activeTool,
);

const showColor = computed(
  () =>
    effectiveTool.value !== "select" &&
    effectiveTool.value !== "blur" &&
    effectiveTool.value !== "crop",
);

const size = computed(() => TOOL_SIZE[effectiveTool.value]);

const showBlurMode = computed(() => effectiveTool.value === "blur");

const blurModes = computed(() => [
  { id: "pixelate" as const, label: t("editor.style.pixelate") },
  { id: "blur" as const, label: t("editor.style.blur") },
]);

const isVisible = computed(() => showColor.value || showBlurMode.value);
</script>

<template>
  <!-- Keeps the focus where it is: these can be used while typing a text. -->
  <div
    v-if="isVisible"
    @mousedown.prevent
    class="flex flex-col gap-3 border-t border-white/15 pt-3"
  >
    <div v-if="showColor" class="flex flex-col gap-2">
      <span class="px-2 text-caption font-medium text-rail-muted">
        {{ t("editor.style.color") }}
      </span>
      <div class="grid grid-cols-4 gap-1.5 px-1">
        <AppTooltip
          v-for="color in COLOR_PRESETS"
          :key="color"
          :label="t('editor.style.colorAria', { color })"
        >
          <button
            type="button"
            class="relative flex size-[22px] items-center justify-center rounded-full transition-transform duration-100 active:scale-90"
            :class="
              props.style.stroke === color
                ? 'shadow-[0_0_0_2px_var(--color-sidebar),0_0_0_4px_#F7F6F2]'
                : 'shadow-[0_0_0_1px_rgb(247_246_242_/_.55)] hover:scale-110'
            "
            :style="{ backgroundColor: color }"
            :aria-label="t('editor.style.colorAria', { color })"
            :aria-pressed="props.style.stroke === color"
            @click="emit('update:stroke', color)"
          >
            <IconCheck
              v-if="props.style.stroke === color"
              class="size-3"
              :class="isLightColor(color) ? 'text-black/75' : 'text-white'"
              stroke-width="3"
            />
          </button>
        </AppTooltip>
      </div>
    </div>

    <EditorSizePicker
      v-if="size"
      :name="size"
      :value="props.style[size]"
      @update="emit('update:size', size, $event)"
    />

    <div v-if="showBlurMode" class="flex flex-col gap-2">
      <span class="px-2 text-caption font-medium text-rail-muted">
        {{ t("editor.style.obscure") }}
      </span>
      <div class="grid grid-cols-2 gap-1 px-1">
        <AppTooltip
          v-for="mode in blurModes"
          :key="mode.id"
          :label="mode.label"
        >
          <button
            type="button"
            class="h-6 w-full rounded-[5px] px-2 text-subhead transition-colors duration-100"
            :class="
              props.style.blurMode === mode.id
                ? 'bg-[#F7F6F2] font-semibold text-ink'
                : 'text-rail-muted hover:bg-white/10 hover:text-rail-fg'
            "
            :aria-pressed="props.style.blurMode === mode.id"
            :aria-label="mode.label"
            @click="emit('update:blurMode', mode.id)"
          >
            {{ mode.label }}
          </button>
        </AppTooltip>
      </div>
    </div>
  </div>
</template>
