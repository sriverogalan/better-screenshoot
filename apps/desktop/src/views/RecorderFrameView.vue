<script setup lang="ts">
import { onMounted, onUnmounted } from "vue";

/** Outline around the region being recorded. The window is 4 points larger per side. */
onMounted(() => document.documentElement.classList.add("overlay-mode"));
onUnmounted(() => document.documentElement.classList.remove("overlay-mode"));
</script>

<template>
  <div class="h-full w-full rounded-[4px] border-[3px] border-[#E8B931]" />
</template>
