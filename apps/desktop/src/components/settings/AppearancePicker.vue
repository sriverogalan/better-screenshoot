<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import type { AppAppearance } from "@better-screenshoot/shared-types";

const model = defineModel<AppAppearance>({ required: true });

const { t } = useI18n();

const options = computed(() => [
  { value: "auto" as const, label: t("settings.appearanceOptions.auto") },
  { value: "light" as const, label: t("settings.appearanceOptions.light") },
  { value: "dark" as const, label: t("settings.appearanceOptions.dark") },
]);
</script>

<template>
  <div class="flex gap-4" role="radiogroup" :aria-label="t('settings.theme')">
    <button
      v-for="option in options"
      :key="option.value"
      type="button"
      role="radio"
      class="group flex flex-col items-center gap-1.5 outline-none"
      :aria-checked="model === option.value"
      @click="model = option.value"
    >
      <span
        class="relative block h-[46px] w-[68px] overflow-hidden rounded-[7px] transition-shadow duration-150"
        :class="
          model === option.value
            ? 'shadow-[0_0_0_3px_var(--color-sidebar)]'
            : 'shadow-[0_1px_2px_rgb(20_24_28_/_.12)] group-hover:shadow-[0_0_0_3px_var(--color-hover)]'
        "
      >
        <span class="thumb absolute inset-0" :class="`thumb-${option.value}`" />
        <span class="thumb-window absolute bottom-0 left-2.5 right-0 top-2 rounded-tl-[4px]" :class="`thumb-${option.value}`">
          <span class="flex gap-[2px] p-[3px]">
            <span class="size-[3px] rounded-full bg-[#FF5F57]" />
            <span class="size-[3px] rounded-full bg-[#FEBC2E]" />
            <span class="size-[3px] rounded-full bg-[#28C840]" />
          </span>
          <span class="thumb-accent ml-[3px] mt-[2px] block h-[4px] w-5 rounded-full" />
          <span class="thumb-line ml-[3px] mt-[3px] block h-[3px] w-8 rounded-full" />
          <span class="thumb-line ml-[3px] mt-[2px] block h-[3px] w-6 rounded-full" />
        </span>
      </span>
      <span
        class="text-subhead"
        :class="model === option.value ? 'font-semibold text-fg' : 'text-fg-muted'"
      >
        {{ option.label }}
      </span>
    </button>
  </div>
</template>

<style scoped>
.thumb-light.thumb {
  background: #1f4e79;
}

.thumb-dark.thumb {
  background: #0a1c30;
}

.thumb-auto.thumb {
  background: linear-gradient(90deg, #1f4e79 0 50%, #0a1c30 50% 100%);
}

.thumb-light.thumb-window {
  background: #f7f6f2;
  --thumb-line: rgb(31 78 121 / 0.22);
}

.thumb-dark.thumb-window {
  background: #12304c;
  --thumb-line: rgb(213 226 238 / 0.28);
}

.thumb-auto.thumb-window {
  background: linear-gradient(90deg, #f7f6f2 0 calc(50% - 5px), #12304c calc(50% - 5px) 100%);
  --thumb-line: rgb(31 78 121 / 0.28);
}

.thumb-accent {
  background: #e8b931;
}

.thumb-line {
  background: var(--thumb-line);
}
</style>
