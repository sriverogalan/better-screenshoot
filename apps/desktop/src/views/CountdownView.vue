<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useRoute } from "vue-router";
import { useI18n } from "vue-i18n";

const { t } = useI18n();
const route = useRoute();

const raw = Array.isArray(route.query.secs) ? route.query.secs[0] : route.query.secs;
const total = Math.max(0, Math.min(30, Number.parseInt(String(raw ?? "0"), 10) || 0));

const remaining = ref(total);
let timer: number | null = null;

/** Fraction of the ring still filled, so the sweep matches the remaining time. */
const progress = computed(() =>
  total > 0 ? Math.max(0, Math.min(1, remaining.value / total)) : 0,
);

const circumference = 2 * Math.PI * 58;

const dashOffset = computed(() => circumference * (1 - progress.value));

onMounted(() => {
  document.documentElement.classList.add("countdown-mode");
  if (total === 0) return;

  timer = window.setInterval(() => {
    if (remaining.value <= 1) {
      remaining.value = 0;
      if (timer !== null) {
        window.clearInterval(timer);
        timer = null;
      }
      return;
    }
    remaining.value -= 1;
  }, 1000);
});

onUnmounted(() => {
  document.documentElement.classList.remove("countdown-mode");
  if (timer !== null) {
    window.clearInterval(timer);
    timer = null;
  }
});
</script>

<template>
  <div
    class="flex h-full w-full items-center justify-center"
    role="status"
    :aria-label="t('countdown.waiting', { seconds: remaining })"
  >
    <div class="countdown-badge relative flex size-[116px] items-center justify-center">
      <svg class="absolute inset-0 size-full -rotate-90" viewBox="0 0 128 128" aria-hidden="true">
        <circle cx="64" cy="64" r="58" fill="none" stroke="rgba(255,255,255,0.16)" stroke-width="6" />
        <circle
          cx="64"
          cy="64"
          r="58"
          fill="none"
          stroke="#E8B931"
          stroke-width="6"
          stroke-linecap="round"
          :stroke-dasharray="circumference"
          :stroke-dashoffset="dashOffset"
          class="transition-[stroke-dashoffset] duration-1000 ease-linear"
        />
      </svg>
      <span class="tabular-nums text-[44px] font-semibold leading-none text-white">
        {{ remaining }}
      </span>
    </div>
  </div>
</template>

<style scoped>
.countdown-badge {
  border-radius: 999px;
  background: rgba(20, 24, 28, 0.82);
  backdrop-filter: blur(14px);
  box-shadow:
    0 12px 32px rgba(0, 0, 0, 0.38),
    0 0 0 1px rgba(255, 255, 255, 0.08);
}
</style>
