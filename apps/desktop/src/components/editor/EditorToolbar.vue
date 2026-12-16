<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import {
  IconCopy,
  IconCrop,
  IconFileZip,
  IconPin,
  IconTextRecognition,
} from "@tabler/icons-vue";
import { formatBytes } from "../../lib/format-bytes";
import AppButton from "../ui/AppButton.vue";
import AppTooltip from "../ui/AppTooltip.vue";
import AlertBanner from "../ui/AlertBanner.vue";

const props = defineProps<{
  actionBusy: boolean;
  actionError: string | null;
  canExport: boolean;
  imageWidth: number;
  imageHeight: number;
  zoomPercent: number;
  hasCapture: boolean;
  compress: boolean;
  pngBytes: number | null;
  jpegBytes: number | null;
  sizesBusy: boolean;
  textBusy: boolean;
  ocrSupported: boolean;
  notice: string | null;
  isCropped: boolean;
}>();

const emit = defineEmits<{
  "update:compress": [value: boolean];
  copyAndDiscard: [];
  copyAndSave: [];
  copyText: [];
  pin: [];
  resetCrop: [];
}>();

const { t } = useI18n();

const sizeLabel = computed(() => {
  if (props.pngBytes == null || props.jpegBytes == null) {
    return props.sizesBusy ? t("editor.compress.estimating") : null;
  }
  return t("editor.compress.sizes", {
    png: formatBytes(props.pngBytes),
    jpeg: formatBytes(props.jpegBytes),
  });
});

const toolButtonClass =
  "inline-flex h-7 items-center gap-1.5 rounded-lg px-2 text-caption text-fg-muted enabled:hover:bg-hover enabled:hover:text-fg disabled:opacity-30";
</script>

<template>
  <header data-tauri-drag-region class="relative z-10 shrink-0 border-b border-sep bg-content">
    <div data-tauri-drag-region class="flex h-[52px] items-center gap-3 px-4">
    <div data-tauri-drag-region class="min-w-0">
      <h1 data-tauri-drag-region class="truncate text-caption font-semibold text-fg-muted">
        {{ t("editor.title") }}
      </h1>
      <p
        v-if="hasCapture"
        data-tauri-drag-region
        class="truncate text-body font-semibold tabular-nums text-fg"
      >
        {{
          t("editor.dimensions", {
            width: imageWidth,
            height: imageHeight,
            zoom: zoomPercent,
          })
        }}
      </p>
    </div>

    <div class="ml-auto flex shrink-0 items-center gap-2">
        <AppTooltip :label="t('editor.resetCrop')" :disabled="!isCropped">
          <button
            type="button"
            :class="toolButtonClass"
            :disabled="actionBusy || !isCropped"
            :aria-label="t('editor.resetCrop')"
            @click="emit('resetCrop')"
          >
            <IconCrop class="size-[15px]" stroke-width="1.75" />
            <span class="hidden whitespace-nowrap xl:inline">{{ t("editor.resetCrop") }}</span>
          </button>
        </AppTooltip>
        <AppTooltip :label="t('editor.copyText')" :disabled="!canExport || !ocrSupported">
          <button
            type="button"
            :class="toolButtonClass"
            :disabled="actionBusy || textBusy || !canExport || !ocrSupported"
            :aria-label="t('editor.copyText')"
            @click="emit('copyText')"
          >
            <IconTextRecognition class="size-[15px]" stroke-width="1.75" />
            <span class="hidden whitespace-nowrap xl:inline">{{ t("editor.copyText") }}</span>
          </button>
        </AppTooltip>
        <AppTooltip :label="t('editor.pin')" :disabled="!canExport">
          <button
            type="button"
            :class="toolButtonClass"
            :disabled="actionBusy || !canExport"
            :aria-label="t('editor.pin')"
            @click="emit('pin')"
          >
            <IconPin class="size-[15px]" stroke-width="1.75" />
          </button>
        </AppTooltip>
        <AppTooltip
          :label="compress ? t('editor.compress.on') : t('editor.compress.off')"
          :disabled="!canExport"
        >
          <button
            type="button"
            class="inline-flex h-7 items-center gap-1.5 rounded-lg px-2 text-caption disabled:opacity-30"
            :class="
              compress
                ? 'bg-sidebar font-semibold text-rail-fg'
                : 'text-fg-muted hover:bg-hover hover:text-fg'
            "
            :disabled="actionBusy || !canExport"
            :aria-pressed="compress"
            :aria-label="t('editor.compress.label')"
            @click="emit('update:compress', !compress)"
          >
            <IconFileZip class="size-[15px]" stroke-width="1.75" />
            <span class="hidden whitespace-nowrap sm:inline">{{ t("editor.compress.label") }}</span>
          </button>
        </AppTooltip>
        <span
          v-if="sizeLabel && canExport"
          class="hidden max-w-[160px] truncate text-caption tabular-nums text-fg-muted lg:inline"
          :title="sizeLabel"
        >
          {{ sizeLabel }}
        </span>
        <AppButton
          :disabled="actionBusy || !canExport"
          @click="emit('copyAndDiscard')"
        >
          {{ t("editor.copyAndDiscard") }}
        </AppButton>
        <AppButton
          variant="primary"
          class="!bg-canary !text-ink enabled:hover:!brightness-95"
          :disabled="actionBusy || !canExport"
          @click="emit('copyAndSave')"
        >
          <IconCopy class="size-3.5" stroke-width="2" />
          {{ t("editor.copyAndSave") }}
        </AppButton>
    </div>
    </div>

    <AlertBanner v-if="actionError" tone="danger" class="mx-4 mb-3">
      {{ actionError }}
    </AlertBanner>
    <AlertBanner v-else-if="notice" tone="info" class="mx-4 mb-3">
      {{ notice }}
    </AlertBanner>
  </header>
</template>
