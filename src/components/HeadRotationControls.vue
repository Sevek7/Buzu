<script setup lang="ts">
import { ref, watch } from 'vue';
import { config } from '../character/BuzuConfig';
import type { HeadRotation } from '../character/characterTypes';
import type { AnimationStatus } from '../animation/AnimationController';
const props=defineProps<{status:AnimationStatus;headDebug:boolean}>();
const emit=defineEmits<{rotation:[rotation:Partial<HeadRotation>];reset:[];tracking:[enabled:boolean];debug:[enabled:boolean]}>();
const yaw=ref(props.status.targetHeadYaw),pitch=ref(props.status.targetHeadPitch);
watch(()=>props.status.targetHeadYaw,value=>yaw.value=value);
watch(()=>props.status.targetHeadPitch,value=>pitch.value=value);
function changeYaw(e:Event){yaw.value=Number((e.target as HTMLInputElement).value);emit('rotation',{yaw:yaw.value,pitch:pitch.value});}
function changePitch(e:Event){pitch.value=Number((e.target as HTMLInputElement).value);emit('rotation',{yaw:yaw.value,pitch:pitch.value});}
</script>
<template>
  <details class="head-controls">
    <summary>Head rotation</summary>
    <div class="head-settings">
      <label class="speed-row" for="head-yaw"><span>Head yaw</span><output>{{yaw.toFixed(0)}}°</output></label>
      <input id="head-yaw" aria-label="Head yaw" class="speed-slider" type="range" :min="-config.headTracking.yawLimit" :max="config.headTracking.yawLimit" step="1" :value="yaw" @input="changeYaw"/>
      <label class="speed-row" for="head-pitch"><span>Head pitch</span><output>{{pitch.toFixed(0)}}°</output></label>
      <input id="head-pitch" aria-label="Head pitch" class="speed-slider" type="range" :min="-config.headTracking.pitchLimit" :max="config.headTracking.pitchLimit" step="1" :value="pitch" @input="changePitch"/>
      <p class="head-current">Actual {{status.headYaw.toFixed(1)}}° yaw / {{status.headPitch.toFixed(1)}}° pitch</p>
      <label class="check-row"><span>Mouse head tracking</span><input type="checkbox" :checked="status.mouseHeadTracking" @change="emit('tracking',($event.target as HTMLInputElement).checked)"/></label>
      <label class="check-row"><span>Show head rig / pivots</span><input type="checkbox" :checked="headDebug" @change="emit('debug',($event.target as HTMLInputElement).checked)"/></label>
      <button class="head-reset" @click="emit('reset')">Reset head rotation</button>
      <p class="head-help">Sliders hold a manual pose. Enable mouse tracking to follow your cursor.</p>
    </div>
  </details>
</template>
