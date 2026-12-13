<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute } from "vue-router";
import { findNavItem } from "../../lib/navigation";
import PageScaffold from "../ui/PageScaffold.vue";
import PendingCaptureBanner from "../PendingCaptureBanner.vue";

const { t } = useI18n();
const route = useRoute();

const navItem = computed(() => findNavItem(route.path));
const title = computed(() => (navItem.value ? t(navItem.value.labelKey) : t("settings.title")));
</script>

<template>
  <PageScaffold :title="title">
    <div class="mx-auto w-full max-w-[620px] px-6 pb-10 pt-1">
      <PendingCaptureBanner />

      <p
        v-if="navItem?.descriptionKey"
        class="mb-6 max-w-[62ch] text-body text-fg-muted"
      >
        {{ t(navItem.descriptionKey) }}
      </p>

      <slot />
    </div>
  </PageScaffold>
</template>
