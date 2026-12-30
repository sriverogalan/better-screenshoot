<script setup lang="ts">
defineProps<{ changes: string[] }>();

/** The notes only use one kind of markup: `code`. Every other piece is inside backticks. */
const pieces = (text: string) => text.split("`");
</script>

<template>
  <ul class="list-disc space-y-1.5 pl-4 text-body text-fg marker:text-fg-muted">
    <li v-for="change in changes" :key="change">
      <template v-for="(piece, index) in pieces(change)" :key="index">
        <code v-if="index % 2" class="rounded bg-hover px-1 font-mono text-subhead">{{ piece }}</code>
        <template v-else>{{ piece }}</template>
      </template>
    </li>
  </ul>
</template>
