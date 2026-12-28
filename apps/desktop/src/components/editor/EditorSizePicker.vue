<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { IconMinus, IconPlus } from "@tabler/icons-vue";
import { stepSize } from "../../lib/editor/sizes";
import { SIZES, type SizeKey } from "../../lib/editor/types";

const props = defineProps<{
  name: SizeKey;
  value: number;
}>();

const emit = defineEmits<{ update: [value: number] }>();

const NAMES = ["S", "M", "L", "XL"];

const { t } = useI18n();

const label = computed(() =>
  t(props.name === "strokeWidth" ? "editor.style.thickness" : "editor.style.size"),
);
const options = computed(() => SIZES[props.name]);

const stepButton =
  "flex size-6 items-center justify-center rounded-[5px] text-rail-muted enabled:hover:bg-white/10 enabled:hover:text-rail-fg disabled:opacity-30";
</script>

<template>
  <div class="flex flex-col gap-1.5" role="group" :aria-label="label">
    <div class="flex items-center pl-2 pr-1">
      <span class="flex-1 text-caption font-medium text-rail-muted">{{ label }}</span>
      <button
        type="button"
        :class="stepButton"
        :disabled="value <= options.min"
        :aria-label="t('editor.style.smaller')"
        :title="t('editor.style.smaller')"
        data-test="smaller"
        @click="emit('update', stepSize(name, value, -1))"
      >
        <IconMinus class="size-3.5" stroke-width="2" aria-hidden="true" />
      </button>
      <span
        class="min-w-7 text-center text-subhead font-semibold tabular-nums text-rail-fg"
        aria-live="polite"
        data-test="value"
      >
        {{ Math.round(value) }}
      </span>
      <button
        type="button"
        :class="stepButton"
        :disabled="value >= options.max"
        :aria-label="t('editor.style.larger')"
        :title="t('editor.style.larger')"
        data-test="larger"
        @click="emit('update', stepSize(name, value, 1))"
      >
        <IconPlus class="size-3.5" stroke-width="2" aria-hidden="true" />
      </button>
    </div>
    <div class="grid grid-cols-4 gap-1 px-1">
      <button
        v-for="(preset, index) in options.presets"
        :key="preset"
        type="button"
        class="flex h-7 items-center justify-center rounded-[5px] text-subhead transition-colors duration-100"
        :class="
          value === preset
            ? 'bg-[#F7F6F2] font-semibold text-ink'
            : 'text-rail-muted hover:bg-white/10 hover:text-rail-fg'
        "
        :aria-pressed="value === preset"
        :aria-label="`${label} ${NAMES[index]}`"
        :title="`${NAMES[index]} · ${preset}`"
        :data-test="`preset-${NAMES[index]}`"
        @click="emit('update', preset)"
      >
        <span
          v-if="name === 'strokeWidth'"
          class="block w-[18px] rounded-full bg-current"
          :style="{ height: `${preset}px` }"
        />
        <template v-else>{{ NAMES[index] }}</template>
      </button>
    </div>
  </div>
</template>
