<script setup lang="ts">
import { ref, watch } from 'vue';
import { discoverTools, type Recipe, type RecipeInput, type RecipeStep as Step, type Tool, type ToolBinding } from './actionClient';
import { getComputerState, type AppLink } from './computerClient';

const props = defineProps<{ recipe: Recipe | null; example: boolean; busy: boolean }>();
const emit = defineEmits<{ save: [recipe: RecipeInput]; cancel: [] }>();
interface DraftStep {
  key: number;
  kind: Step['kind'];
  title: string;
  minutes: number;
  binding: ToolBinding | null;
  app: AppLink | null;
  json: string;
}
let key = 0;
function draft(step?: Step): DraftStep {
  return {
    key: ++key, kind: step?.kind ?? 'reminder', title: step && 'title' in step ? step.title : '',
    minutes: step && 'minutes' in step ? step.minutes : 25,
    binding: step?.kind === 'tool' ? step.binding : null,
    app: step?.kind === 'openApp' ? step.app : null,
    json: step?.kind === 'tool' ? JSON.stringify(step.arguments, null, 2) : '{}',
  };
}
const name = ref(props.recipe?.name ?? (props.example ? 'Focus and take a break' : ''));
const steps = ref<DraftStep[]>(props.recipe?.steps.map(draft) ?? (props.example ? [
  draft({ kind: 'focus', title: 'Focus session', minutes: 25 }),
  draft({ kind: 'reminder', title: 'Back to work after your break', minutes: 30 }),
] : [draft()]));
const tools = ref<Tool[]>([]);
const discovered = ref(false);
const discovering = ref(false);
const error = ref('');
const apps = ref<AppLink[]>([]);
watch(()=>steps.value.some(step=>step.kind==='openApp'), async needed=>{
  if (!needed) return;
  try { apps.value=(await getComputerState()).programs.map(program=>program.app); }
  catch (cause) { error.value=String(cause); }
}, {immediate:true});
const toolKey = (binding: ToolBinding) => [binding.connectionKey, binding.name, binding.definition].join('/');
function selected(step: DraftStep) {
  return tools.value.find(tool => step.binding && toolKey(tool.binding) === toolKey(step.binding));
}
async function findTools() {
  discovering.value = true;
  error.value = '';
  try { tools.value = await discoverTools(); discovered.value = true; }
  catch (cause) { error.value = String(cause); }
  finally { discovering.value = false; }
}
function move(index: number, offset: -1 | 1) {
  const to = index + offset;
  if (to < 0 || to >= steps.value.length) return;
  const [step] = steps.value.splice(index, 1);
  steps.value.splice(to, 0, step);
}
function submit() {
  error.value = '';
  try {
    const result: Step[] = steps.value.map((step, index) => {
      if (step.kind === 'tool') {
        if (!step.binding) throw Error(`Step ${index + 1} needs a tool from Integrations.`);
        let args: unknown;
        try { args = JSON.parse(step.json); }
        catch { throw Error(`Enter valid JSON for step ${index + 1}.`); }
        if (!args || typeof args !== 'object' || Array.isArray(args)) throw Error(`Enter a JSON object for step ${index + 1}.`);
        return { kind: 'tool', binding: step.binding, arguments: args as Record<string, unknown> };
      }
      if (step.kind === 'checkResource') return { kind: 'checkResource' };
      if (step.kind === 'openApp') {
        if (!step.app) throw Error(`Step ${index + 1} needs an approved app.`);
        return { kind:'openApp',app:step.app };
      }
      return { kind: step.kind, title: step.title, minutes: step.minutes };
    });
    emit('save', { id: props.recipe?.id ?? null, name: name.value, steps: result });
  } catch (cause) { error.value = cause instanceof Error ? cause.message : String(cause); }
}
</script>

<template>
  <form class="recipe-form" @submit.prevent="submit">
    <label class="recipe-name">Recipe name<input v-model="name" required maxlength="80" dir="auto" placeholder="e.g. Focus and take a break"></label>
    <fieldset v-for="(step,index) in steps" :key="step.key" class="recipe-step">
      <legend>Step {{index+1}}</legend>
      <div class="recipe-step-header">
        <label><span class="visually-hidden">Step type</span>
          <select v-model="step.kind">
            <option value="reminder">Schedule reminder</option>
            <option value="focus">Start focus timer</option>
            <option value="checkResource">Check connected resource</option>
            <option value="tool">Run integration tool</option>
            <option value="openApp">Open approved app</option>
          </select>
        </label>
        <div class="recipe-step-controls">
          <button type="button" :disabled="index===0" :aria-label="`Move step ${index+1} up`" title="Move up" @click="move(index,-1)">↑</button>
          <button type="button" :disabled="index===steps.length-1" :aria-label="`Move step ${index+1} down`" title="Move down" @click="move(index,1)">↓</button>
          <button type="button" :disabled="steps.length===1" @click="steps.splice(index,1)">Remove</button>
        </div>
      </div>
      <div v-if="step.kind==='focus'||step.kind==='reminder'" class="recipe-fields">
        <label>Title<input v-model="step.title" dir="auto" required maxlength="100"></label>
        <label>Minutes<input v-model.number="step.minutes" type="number" min="1" max="10080" required></label>
      </div>
      <p v-else-if="step.kind==='checkResource'" class="group-intro">Check the resource selected in Integrations and keep any update in the inbox.</p>
      <template v-else-if="step.kind==='openApp'">
        <label>Approved app<select :value="step.app?.id??''" required
          @change="step.app=apps.find(app=>app.id===Number(($event.target as HTMLSelectElement).value))??null">
          <option value="">Choose an app</option>
          <option v-if="step.app&&!apps.some(app=>app.id===step.app?.id)" :value="step.app.id">{{step.app.name}} (permission unavailable)</option>
          <option v-for="app in apps" :key="app.id" :value="app.id">{{app.name}}</option>
        </select></label>
        <p v-if="!apps.length" class="group-intro">Allow an application in Computer Tools to use it here.</p>
      </template>
      <template v-else>
        <div class="recipe-step-header">
          <label>Tool<select :value="step.binding ? toolKey(step.binding) : ''" required
            @change="step.binding=tools.find(item=>toolKey(item.binding)===($event.target as HTMLSelectElement).value)?.binding??null">
            <option value="">Choose a tool</option>
            <option v-if="step.binding&&!selected(step)" :value="toolKey(step.binding)">{{step.binding.title}} (saved)</option>
            <option v-for="tool in tools" :key="toolKey(tool.binding)" :value="toolKey(tool.binding)">{{tool.binding.title}} · {{tool.binding.name}}</option>
          </select></label>
          <button type="button" :disabled="discovering||busy" @click="findTools">{{discovering?'Discovering…':'Discover tools'}}</button>
        </div>
        <p v-if="discovered&&!tools.length" class="group-intro">No supported tools were found on the connected server.</p>
        <p v-if="selected(step)?.description" class="group-intro" dir="auto">{{selected(step)?.description}}</p>
        <details v-if="selected(step)" class="action-details"><summary>Input schema</summary><pre>{{JSON.stringify(selected(step)?.inputSchema,null,2)}}</pre></details>
        <label>Arguments (JSON)<textarea v-model="step.json" rows="4" maxlength="4096" spellcheck="false"></textarea></label>
      </template>
    </fieldset>
    <p v-if="error" class="dashboard-alert" role="alert">{{error}}</p>
    <div class="button-row">
      <button type="button" :disabled="steps.length>=8||busy" @click="steps.push(draft())">Add step</button>
      <button type="button" :disabled="busy" @click="emit('cancel')">Cancel</button>
      <button type="submit" class="primary" :disabled="busy">Save recipe</button>
    </div>
  </form>
</template>
