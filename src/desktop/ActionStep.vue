<script setup lang="ts">
import { stepLabel, type Step } from './actionClient';
defineProps<{ step: Step; review?: boolean }>();
</script>

<template>
  <strong dir="auto">{{stepLabel(step)}}</strong>
  <p v-if="step.kind==='focus'||step.kind==='reminder'" class="action-step-description"><span dir="auto">{{step.title}}</span> · {{step.minutes}} min</p>
  <p v-else-if="step.kind==='openWebsite'" class="action-step-description"><code>{{step.url}}</code></p>
  <p v-else-if="step.kind==='openApp'&&review" class="action-step-description"><code>{{step.app.path}}</code></p>
  <template v-else-if="step.kind==='tool'">
    <p class="action-step-description"><span dir="auto">{{step.binding.source}}</span> · <code>{{step.binding.name}}</code></p>
    <template v-if="review">
      <p class="action-step-description">Destination <code>{{step.binding.destination}}</code></p>
      <pre class="action-arguments">{{JSON.stringify(step.arguments,null,2)}}</pre>
    </template>
  </template>
</template>
