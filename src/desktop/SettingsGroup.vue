<script setup lang="ts">
import { useId } from 'vue';
import DashboardIcon from './DashboardIcon.vue';
import type { DashboardSection } from './dashboardSections';

defineProps<{
  title: string;
  description?: string;
  icon: DashboardSection;
}>();

const titleId = useId();
</script>

<template>
  <section class="settings-group" :aria-labelledby="titleId">
    <header class="settings-group-heading">
      <span class="settings-group-icon"><DashboardIcon :name="icon" /></span>
      <div>
        <h2 :id="titleId">{{ title }}</h2>
        <p v-if="description">{{ description }}</p>
      </div>
    </header>
    <div class="settings-group-body"><slot /></div>
  </section>
</template>
