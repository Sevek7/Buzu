<script setup lang="ts">
import type {AnimationStatus} from '../animation/AnimationController';
import type {BehaviorName} from '../character/characterTypes';
import {handStyles,type HandStyle} from '../character/handStyles';
defineProps<{modelValue:HandStyle;status:AnimationStatus}>();
const emit=defineEmits<{ 'update:modelValue':[value:HandStyle];play:[name:BehaviorName];pause:[] }>();
const actions=[['wave','تلويح'],['littleClap','تصفيق'],['peekaboo','استغماية'],['tinyReach','إشارة ووصول']] as const;
</script>
<template>
  <section class="hand-comparison" dir="rtl" aria-label="مقارنة نسخ اليدين">
    <div class="comparison-title"><strong>قارن نسخ اليدين</strong><span>بدّل النسخة أثناء الحركة، أو أوقفها للمقارنة على نفس الوضع.</span></div>
    <div class="hand-choices" role="group" aria-label="نسخة اليدين">
      <button v-for="style in handStyles" :key="style.id" :aria-pressed="modelValue===style.id" @click="emit('update:modelValue',style.id)"><b>{{style.label}}</b><small>{{style.description}}</small></button>
    </div>
    <div class="quick-actions"><span>جرّب الحركة:</span><button v-for="[name,label] in actions" :key="name" :disabled="status.paused||status.dragging" @click="emit('play',name)">{{label}}</button><button class="hold" @click="emit('pause')">{{status.paused?'استكمال الحركة':'إيقاف الحركة'}}</button></div>
  </section>
</template>
<style scoped>
.hand-comparison{width:min(920px,calc(100% - 64px));align-self:center;border:1px solid #e9dfef;border-radius:14px;background:#fff9;padding:15px 20px;color:#79518e;margin:0 0 12px;font-size:12px}
.comparison-title{display:flex;align-items:center;gap:17px;margin-bottom:12px}.comparison-title strong{font-size:14px}.comparison-title span{color:#9e8ba8;font-size:11px}
.hand-choices{display:grid;grid-template-columns:repeat(3,1fr);gap:9px}.hand-choices button{border:1px solid #e5d8ec;background:#fcfafe;border-radius:9px;padding:11px 9px;color:#826394;text-align:right}.hand-choices button[aria-pressed=true]{border-color:#ac84c4;background:#efe3f6;color:#694481}.hand-choices b,.hand-choices small{display:block}.hand-choices b{font-size:12px}.hand-choices small{font-size:10px;color:#a18aaf;margin-top:5px}
.quick-actions{display:flex;flex-wrap:wrap;gap:7px;align-items:center;margin-top:12px}.quick-actions span{color:#a18aaf;margin-left:3px}.quick-actions button{border:1px solid #e8ddec;background:white;border-radius:6px;padding:7px 12px;color:#826394;font-size:11px}.quick-actions .hold{margin-right:auto;background:#f5eff8}
@media(max-width:600px){.hand-comparison{width:calc(100% - 30px);padding:13px 11px}.comparison-title{display:block}.comparison-title span{display:block;margin-top:6px;line-height:1.8}.hand-choices{gap:5px}.hand-choices button{padding:10px 6px}.hand-choices b{font-size:11px}.hand-choices small{font-size:9px;line-height:1.7}.quick-actions{gap:5px}.quick-actions button{padding:7px 9px}}
</style>
