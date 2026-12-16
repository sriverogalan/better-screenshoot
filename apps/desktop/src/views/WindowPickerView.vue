<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useRouter } from "vue-router";
import {
  IconAppWindow,
  IconArrowLeft,
  IconLoader2,
  IconRefresh,
} from "@tabler/icons-vue";
import AppButton from "../components/ui/AppButton.vue";
import AppTextField from "../components/ui/AppTextField.vue";
import AlertBanner from "../components/ui/AlertBanner.vue";
import PageScaffold from "../components/ui/PageScaffold.vue";
import { captureWindow, listCaptureWindows, type CaptureWindowEntry } from "../lib/tauri";
import { translateAppError } from "../i18n/resolveError";
import type { AppErrorPayload } from "../i18n/resolveError";

const { t } = useI18n();
const router = useRouter();
const windows = ref<CaptureWindowEntry[]>([]);
const loading = ref(true);
const capturingId = ref<number | null>(null);
const error = ref<string | null>(null);
const query = ref("");

const filtered = computed(() => {
  const needle = query.value.trim().toLowerCase();
  if (!needle) return windows.value;
  return windows.value.filter(
    (item) =>
      item.app_name.toLowerCase().includes(needle) ||
      item.title.toLowerCase().includes(needle),
  );
});

async function load() {
  loading.value = true;
  error.value = null;
  try {
    windows.value = await listCaptureWindows();
  } catch (err) {
    error.value =
      err instanceof Error ? translateAppError(t, err.message) : t("errors.captureFailed");
  } finally {
    loading.value = false;
  }
}

async function capture(item: CaptureWindowEntry) {
  if (capturingId.value !== null) return;
  capturingId.value = item.id;
  error.value = null;
  try {
    await captureWindow(item.id);
  } catch (err) {
    error.value =
      err instanceof Error ? translateAppError(t, err.message) : t("errors.captureFailed");
  } finally {
    capturingId.value = null;
  }
}

function back() {
  void router.push("/history");
}

let unlisteners: UnlistenFn[] = [];

onMounted(async () => {
  await load();
  unlisteners = await Promise.all([
    listen<string | AppErrorPayload>("capture-error", (event) => {
      error.value = translateAppError(t, event.payload);
    }),
  ]);
});

onUnmounted(() => {
  unlisteners.forEach((unlisten) => unlisten());
});
</script>

<template>
  <PageScaffold :title="t('windowPicker.title')" :subtitle="t('windowPicker.subtitle')">
    <template #actions>
      <AppButton size="sm" @click="back">
        <IconArrowLeft class="size-3.5" stroke-width="2" />
        {{ t("windowPicker.back") }}
      </AppButton>
      <AppButton size="sm" :disabled="loading" @click="load">
        <IconRefresh class="size-3.5" stroke-width="2" />
        {{ t("windowPicker.refresh") }}
      </AppButton>
    </template>

    <div class="flex min-h-full flex-col gap-4 px-6 pb-10 pt-2">
      <AppTextField
        v-model="query"
        :placeholder="t('windowPicker.search')"
        :aria-label="t('windowPicker.search')"
      />

      <AlertBanner v-if="error" tone="danger">{{ error }}</AlertBanner>

      <div v-if="loading" class="flex flex-1 items-center justify-center gap-2 text-fg-muted">
        <IconLoader2 class="size-4 animate-spin" aria-hidden="true" />
        <span>{{ t("windowPicker.loading") }}</span>
      </div>

      <p
        v-else-if="filtered.length === 0"
        class="flex flex-1 items-center justify-center text-body text-fg-muted"
      >
        {{ t("windowPicker.empty") }}
      </p>

      <ul v-else class="flex flex-col gap-1">
        <li v-for="item in filtered" :key="item.id">
          <button
            type="button"
            class="flex w-full items-center gap-3 rounded-lg px-3 py-2.5 text-left hover:bg-hover disabled:opacity-60"
            :disabled="capturingId !== null"
            @click="capture(item)"
          >
            <IconAppWindow class="size-4 shrink-0 text-fg-muted" stroke-width="1.75" />
            <span class="min-w-0 flex-1">
              <span class="block truncate text-body font-semibold text-fg">
                {{ item.title || item.app_name }}
              </span>
              <span class="block truncate text-caption text-fg-muted">
                {{ item.app_name }} · {{ item.width }} × {{ item.height }}
                <template v-if="!item.on_current_space">
                  · {{ t("windowPicker.otherSpace") }}
                </template>
              </span>
            </span>
            <IconLoader2
              v-if="capturingId === item.id"
              class="size-4 shrink-0 animate-spin text-fg-muted"
              aria-hidden="true"
            />
          </button>
        </li>
      </ul>
    </div>
  </PageScaffold>
</template>
