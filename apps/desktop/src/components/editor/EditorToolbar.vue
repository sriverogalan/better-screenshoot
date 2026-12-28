<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import {
  IconCheck,
  IconCopy,
  IconCrop,
  IconDeviceFloppy,
  IconFolderOpen,
  IconPin,
  IconTextRecognition,
  IconTrash,
  IconZoomIn,
  IconZoomOut,
} from "@tabler/icons-vue";
import AppButton from "../ui/AppButton.vue";
import AppTooltip from "../ui/AppTooltip.vue";
import AlertBanner from "../ui/AlertBanner.vue";
import AppBadge from "../ui/AppBadge.vue";
import { useShortcutLabels } from "../../composables/useShortcutLabels";

const props = defineProps<{
  /** A recording can be copied or deleted, but not edited. */
  isGif: boolean;
  busy: boolean;
  ready: boolean;
  /** Copy works from the file, before the image has loaded. */
  canCopy?: boolean;
  /** Save works from the file, before the image has loaded. */
  canSave?: boolean;
  /** The capture is not in the library: saving it automatically failed. */
  unsaved?: boolean;
  width: number;
  height: number;
  zoomPercent: number;
  isCropped: boolean;
  copied: boolean;
  error: string | null;
  notice: string | null;
  /** Space for the window buttons when nothing else is on their left. */
  insetWindowButtons: boolean;
}>();

const emit = defineEmits<{
  copy: [];
  save: [];
  saveAs: [];
  copyText: [];
  pin: [];
  remove: [];
  reveal: [];
  close: [];
  resetCrop: [];
  zoomIn: [];
  zoomOut: [];
  zoomReset: [];
}>();

const { t } = useI18n();
const { withShortcut } = useShortcutLabels();

const disabled = computed(() => props.busy || !props.ready);
const copyDisabled = computed(() => props.busy || !(props.ready || props.canCopy));
const saveDisabled = computed(() => props.busy || !(props.ready || props.canSave));

const iconButton =
  "inline-flex size-7 items-center justify-center rounded-lg text-fg-muted enabled:hover:bg-hover enabled:hover:text-fg disabled:opacity-30";
</script>

<template>
  <header data-tauri-drag-region class="relative z-10 shrink-0 border-b border-sep bg-content">
    <div
      data-tauri-drag-region
      class="flex h-[52px] items-center gap-2 px-4"
      :class="insetWindowButtons ? 'pl-[92px]' : undefined"
    >
      <p
        data-tauri-drag-region
        class="shrink-0 whitespace-nowrap text-subhead tabular-nums text-fg-muted"
      >
        <template v-if="ready">{{ width }} × {{ height }}</template>
      </p>
      <AppBadge v-if="unsaved" tone="warning">{{ t("editor.notSaved") }}</AppBadge>

      <div v-if="!isGif" class="flex items-center">
        <AppTooltip :label="withShortcut(t('editor.zoomOut'), 'zoom_out')">
          <button
            type="button"
            :class="iconButton"
            :disabled="!ready"
            :aria-label="t('editor.zoomOut')"
            @click="emit('zoomOut')"
          >
            <IconZoomOut class="size-4" stroke-width="1.75" />
          </button>
        </AppTooltip>
        <AppTooltip :label="withShortcut(t('editor.zoomFit'), 'zoom_reset')">
          <button
            type="button"
            class="h-7 min-w-[46px] rounded-lg text-subhead tabular-nums text-fg-muted enabled:hover:bg-hover enabled:hover:text-fg disabled:opacity-30"
            :disabled="!ready"
            :aria-label="t('editor.zoomFit')"
            @click="emit('zoomReset')"
          >
            {{ zoomPercent }}%
          </button>
        </AppTooltip>
        <AppTooltip :label="withShortcut(t('editor.zoomIn'), 'zoom_in')">
          <button
            type="button"
            :class="iconButton"
            :disabled="!ready"
            :aria-label="t('editor.zoomIn')"
            @click="emit('zoomIn')"
          >
            <IconZoomIn class="size-4" stroke-width="1.75" />
          </button>
        </AppTooltip>
      </div>

      <div class="ml-auto flex shrink-0 items-center gap-1">
        <AppButton v-if="isCropped" size="sm" class="mr-1" :disabled="busy" @click="emit('resetCrop')">
          <IconCrop class="size-3.5" stroke-width="2" />
          {{ t("editor.resetCrop") }}
        </AppButton>
        <AppTooltip v-if="!isGif" :label="withShortcut(t('editor.copyText'), 'copy_text')">
          <button
            type="button"
            :class="iconButton"
            :disabled="disabled"
            :aria-label="t('editor.copyText')"
            @click="emit('copyText')"
          >
            <IconTextRecognition class="size-4" stroke-width="1.75" />
          </button>
        </AppTooltip>
        <AppTooltip v-if="!isGif" :label="withShortcut(t('editor.pin'), 'pin')">
          <button
            type="button"
            :class="iconButton"
            :disabled="disabled"
            :aria-label="t('editor.pin')"
            @click="emit('pin')"
          >
            <IconPin class="size-4" stroke-width="1.75" />
          </button>
        </AppTooltip>
        <AppTooltip :label="withShortcut(t('editor.delete'), 'delete_capture')">
          <button
            type="button"
            :class="iconButton"
            class="enabled:hover:!text-danger"
            :disabled="busy"
            :aria-label="t('editor.delete')"
            @click="emit('remove')"
          >
            <IconTrash class="size-4" stroke-width="1.75" />
          </button>
        </AppTooltip>

        <div class="mx-1.5 h-5 w-px bg-sep" aria-hidden="true" />

        <div class="flex items-center gap-2">
          <AppButton v-if="isGif" :disabled="busy" @click="emit('reveal')">
            <IconFolderOpen class="size-3.5" stroke-width="2" />
            {{ t("menubar.revealInFinder") }}
          </AppButton>
          <AppTooltip v-else :label="withShortcut(t('editor.saveAs'), 'save_as')">
            <AppButton :disabled="disabled" @click="emit('saveAs')">
              {{ t("editor.saveAs") }}
            </AppButton>
          </AppTooltip>
          <AppTooltip :label="withShortcut(t('editor.copyHint'), 'copy')">
            <AppButton class="min-w-[92px]" :disabled="copyDisabled" @click="emit('copy')">
              <IconCheck v-if="copied" class="size-3.5 text-success" stroke-width="2.5" />
              <IconCopy v-else class="size-3.5" stroke-width="2" />
              {{ copied ? t("editor.copied") : t("editor.copy") }}
            </AppButton>
          </AppTooltip>
          <AppButton
            v-if="isGif"
            class="!bg-canary !text-ink enabled:hover:!brightness-95"
            @click="emit('close')"
          >
            {{ t("editor.done") }}
          </AppButton>
          <AppTooltip v-else :label="withShortcut(t('editor.saveHint'), 'save')">
            <AppButton
              class="!bg-canary !text-ink enabled:hover:!brightness-95"
              :disabled="saveDisabled"
              @click="emit('save')"
            >
              <IconDeviceFloppy class="size-3.5" stroke-width="2" />
              {{ t("editor.save") }}
            </AppButton>
          </AppTooltip>
        </div>
      </div>
    </div>

    <AlertBanner v-if="error" tone="danger" class="mx-4 mb-3">
      {{ error }}
    </AlertBanner>
    <AlertBanner v-else-if="notice" tone="info" class="mx-4 mb-3">
      {{ notice }}
    </AlertBanner>
  </header>
</template>
