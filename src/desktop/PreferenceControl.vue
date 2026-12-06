<script setup lang="ts">
import {useId} from 'vue';
defineProps<{label:string;help?:string;value:unknown;kind?:'switch'|'select'|'range'|'color';options?:readonly {id:string|number;label:string}[];min?:number;max?:number;step?:number;unit?:string;disabled?:boolean}>();
const emit=defineEmits<{change:[value:unknown]}>(),id=useId();
</script>
<template><div class="preference-row"><div class="preference-copy"><label :for="id">{{label}}</label><p v-if="help" :id="`${id}-help`">{{help}}</p></div>
 <select v-if="kind==='select'" :id="id" :value="value" :disabled="disabled" :aria-describedby="help?`${id}-help`:undefined" @change="emit('change',($event.target as HTMLSelectElement).value)"><option v-for="option in options" :key="option.id" :value="option.id">{{option.label}}</option></select>
 <div v-else-if="kind==='range'" class="range-control"><output :for="id">{{value}}{{unit}}</output><input :id="id" type="range" :value="value" :min="min" :max="max" :step="step??1" :disabled="disabled" :aria-describedby="help?`${id}-help`:undefined" @change="emit('change',Number(($event.target as HTMLInputElement).value))"></div>
 <input v-else-if="kind==='color'" :id="id" type="color" :value="value??'#6a2eff'" :disabled="disabled" :aria-describedby="help?`${id}-help`:undefined" @change="emit('change',($event.target as HTMLInputElement).value)">
 <button v-else :id="id" type="button" class="switch" role="switch" :aria-checked="!!value" :aria-describedby="help?`${id}-help`:undefined" :aria-label="label" :disabled="disabled" @click="emit('change',!value)"><span/></button>
</div></template>
