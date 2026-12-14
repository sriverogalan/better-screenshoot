<script setup lang="ts">
defineProps<{
  label?: string;
  footer?: string;
}>();
</script>

<template>
  <section class="mt-6 first:mt-0">
    <h2 v-if="label" class="px-1 pb-2 pt-1 text-body font-semibold text-fg">
      {{ label }}
    </h2>
    <div class="overflow-hidden rounded-xl border border-sep bg-group">
      <slot />
    </div>
    <p v-if="footer || $slots.footer" class="px-2.5 pt-2 text-subhead text-fg-muted">
      <slot name="footer">{{ footer }}</slot>
    </p>
  </section>
</template>
