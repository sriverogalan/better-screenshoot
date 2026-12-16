<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { IconCheck } from "@tabler/icons-vue";
import type { EditorStyle, Tool } from "../../lib/editor/types";
import {
  COLOR_PRESETS,
  FONT_SIZES,
  STROKE_WIDTHS,
} from "../../lib/editor/types";
import AppTooltip from "../ui/AppTooltip.vue";

const props = defineProps<{
  style: EditorStyle;
  activeTool: Tool;
  selectedTool: Tool | null;
}>();

const emit = defineEmits<{
  "update:stroke": [value: string];
  "update:strokeWidth": [value: number];
  "update:fontSize": [value: number];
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

const showThickness = computed(() =>
  ["arrow", "rect", "highlight", "pen"].includes(effectiveTool.value),
);

const showFont = computed(() => effectiveTool.value === "text");

const showBlurMode = computed(() => effectiveTool.value === "blur");

const blurModes = computed(() => [
  { id: "pixelate" as const, label: t("editor.style.pixelate") },
  { id: "blur" as const, label: t("editor.style.blur") },
]);

const isVisible = computed(
  () =>
    showColor.value ||
    showThickness.value ||
    showFont.value ||
    showBlurMode.value,
);

function isLightColor(hex: string) {
  const value = hex.replace("#", "");
  if (value.length !== 6) return false;
  const r = Number.parseInt(value.slice(0, 2), 16);
  const g = Number.parseInt(value.slice(2, 4), 16);
  const b = Number.parseInt(value.slice(4, 6), 16);
  return (r * 299 + g * 587 + b * 114) / 1000 > 160;
}
</script>

<template>
  <div
    v-if="isVisible"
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
                : 'shadow-[inset_0_0_0_1px_rgb(0_0_0_/_.35)] hover:scale-110'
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

    <div v-if="showThickness" class="flex flex-col gap-2">
      <span class="px-2 text-caption font-medium text-rail-muted">
        {{ t("editor.style.thickness") }}
      </span>
      <div class="grid grid-cols-3 gap-1 px-1">
        <AppTooltip
          v-for="width in STROKE_WIDTHS"
          :key="width"
          :label="`${t('editor.style.thickness')} ${width}`"
        >
          <button
            type="button"
            class="flex h-6 w-9 items-center justify-center rounded-[5px] transition-colors duration-100"
            :class="
              props.style.strokeWidth === width
                ? 'bg-[#F7F6F2] font-semibold text-ink'
                : 'text-rail-muted hover:bg-white/10 hover:text-rail-fg'
            "
            :aria-pressed="props.style.strokeWidth === width"
            :aria-label="`${t('editor.style.thickness')} ${width}`"
            @click="emit('update:strokeWidth', width)"
          >
            <span
              class="block rounded-full bg-current"
              :style="{
                width: '18px',
                height: `${Math.max(1.5, width * 0.9)}px`,
              }"
            />
          </button>
        </AppTooltip>
      </div>
    </div>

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

    <div v-if="showFont" class="flex flex-col gap-2">
      <span class="px-2 text-caption font-medium text-rail-muted">
        {{ t("editor.style.font") }}
      </span>
      <div class="grid grid-cols-4 gap-1 px-1">
        <AppTooltip
          v-for="size in FONT_SIZES"
          :key="size"
          :label="`${t('editor.style.font')} ${size}`"
        >
          <button
            type="button"
            class="h-6 min-w-9 rounded-[5px] px-2 text-subhead tabular-nums transition-colors duration-100"
            :class="
              props.style.fontSize === size
                ? 'bg-[#F7F6F2] font-semibold text-ink'
                : 'text-rail-muted hover:bg-white/10 hover:text-rail-fg'
            "
            :aria-pressed="props.style.fontSize === size"
            :aria-label="`${t('editor.style.font')} ${size}`"
            @click="emit('update:fontSize', size)"
          >
            {{ size }}
          </button>
        </AppTooltip>
      </div>
    </div>
  </div>
</template>
