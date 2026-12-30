<script setup lang="ts">
import SettingsPage from "../../components/settings/SettingsPage.vue";
import AppUpdateSection from "../../components/settings/AppUpdateSection.vue";
import ChangelogSection from "../../components/settings/ChangelogSection.vue";
</script>

<template>
  <SettingsPage>
    <AppUpdateSection />
    <ChangelogSection />
  </SettingsPage>
</template>
