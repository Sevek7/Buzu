<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { isTauri } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { contextDate } from './contextClient';
import { controlRun, getActions, removeRecipe, saveRecipe, statusText, type ActionsState, type Control, type Recipe, type RecipeInput } from './actionClient';
import ActionStep from './ActionStep.vue';
import DashboardIcon from './DashboardIcon.vue';
import RecipeEditor from './RecipeEditor.vue';

const props = defineProps<{ requestedRun?: { id: number } }>();
defineEmits<{ integrations: []; computer: [] }>();
const native = isTauri();
const state = ref<ActionsState>();
const tab = ref<'recipes' | 'activity'>('recipes');
const selectedRecipe = ref<number>();
const selectedRun = ref<number>();
const editing = ref(false);
const example = ref(false);
const editingRecipe = ref<Recipe | null>(null);
const editorKey = ref(0);
const confirmation = ref<'start' | 'delete' | 'forget' | 'verified'>();
const busy = ref(false);
const error = ref('');
const recipe = computed(() => state.value?.recipes.find(item => item.id === selectedRecipe.value));
const run = computed(() => state.value?.runs.find(item => item.id === selectedRun.value));
const activeRun = computed(() => state.value?.runs.find(item => item.status === 'running' || item.status === 'approval'));
const currentStep = computed(() => run.value?.entries.findIndex(entry => entry.status !== 'complete') ?? -1);
const adminRun = computed(() => run.value?.entries.some(entry=>entry.step.kind==='administratorPowerShell') ?? false);
const adminReview = computed(() => {
  const review=state.value?.administratorReview;
  return review?.runId===run.value?.id&&review?.step===currentStep.value?review.request:undefined;
});
const noWork = computed(() => !state.value || Boolean(state.value.error) || busy.value);
let version = 0;
let disposed = false;
let off: UnlistenFn | undefined;

async function refresh() {
  if (!native) return;
  const generation = ++version;
  try {
    const result = await getActions();
    if (disposed || generation !== version) return;
    state.value = result;
    if (!result.recipes.some(item => item.id === selectedRecipe.value)) selectedRecipe.value = result.recipes[0]?.id;
    if (!result.runs.some(item => item.id === selectedRun.value)) selectedRun.value = result.runs[0]?.id;
  } catch (cause) { if (!disposed && generation === version) error.value = String(cause); }
}
async function perform(work: () => Promise<void>) {
  if (noWork.value) return;
  busy.value = true;
  error.value = '';
  try { await work(); await refresh(); }
  catch (cause) { if (!disposed) error.value = String(cause); }
  finally { if (!disposed) busy.value = false; }
}
function show(value: typeof tab.value) {
  tab.value = value;
  confirmation.value = undefined;
}
function openEditor(value: Recipe | null, starter = false) {
  editingRecipe.value = value;
  example.value = starter;
  confirmation.value = undefined;
  editorKey.value++;
  editing.value = true;
}
function save(input: RecipeInput) {
  void perform(async () => {
    selectedRecipe.value = await saveRecipe(input);
    editing.value = false;
  });
}
function selectRecipe(id: number) {
  selectedRecipe.value = id;
  confirmation.value = undefined;
}
function selectRun(id: number) {
  selectedRun.value = id;
  show('activity');
}
watch(()=>props.requestedRun, value=>{if(value)selectRun(value.id);},{immediate:true});
function execute(control: Control) {
  void perform(async () => {
    const id = await controlRun(control);
    confirmation.value = undefined;
    if (id !== null) selectRun(id);
    if (control.action==='forget') selectedRun.value = undefined;
  });
}
function deleteRecipe(id: number) {
  void perform(async () => {
    await removeRecipe(id);
    confirmation.value = undefined;
  });
}
onMounted(async () => {
  if (!native) return;
  try {
    const stop = await listen('buzu-actions-changed', refresh);
    if (disposed) { stop(); return; }
    off = stop;
  } catch (cause) { if (!disposed) error.value = String(cause); }
  if (!disposed) await refresh();
});
onBeforeUnmount(() => { disposed = true; off?.(); });
</script>

<template>
  <div class="action-center">
    <p v-if="!native" class="preview-banner">Open Buzu for Windows to save recipes and run actions.</p>
    <p v-if="error||state?.error" class="dashboard-alert" role="alert">{{error||state?.error}}</p>
    <p class="group-intro">Recipes are also your voice macros: say “Buzu, run <em>name</em>” or tap it on the island's Home. A macro started that way runs every step without asking, except closing apps and integration tools, which wait for your Confirm.</p>
    <div class="action-toolbar">
      <nav aria-label="Action Center views">
        <button :aria-pressed="tab==='recipes'" @click="show('recipes')">Recipes</button>
        <button :aria-pressed="tab==='activity'" @click="show('activity')">Activity</button>
      </nav>
      <button v-if="activeRun" class="action-live" @click="selectRun(activeRun.id)">
        <span class="action-dot" aria-hidden="true"></span>{{state?.stopping===activeRun.id?'Stopping…':statusText[activeRun.status]}} · <span dir="auto">{{activeRun.name}}</span>
      </button>
    </div>
    <div v-show="tab==='recipes'" class="action-layout">
      <aside class="action-index" aria-label="Saved recipes">
        <button class="action-new" :disabled="noWork||editing" @click="openEditor(null)"><DashboardIcon name="plus"/> New recipe</button>
        <button v-for="item in state?.recipes" :key="item.id" :aria-current="item.id===selectedRecipe?'true':undefined"
          :disabled="editing" @click="selectRecipe(item.id)"><span dir="auto">{{item.name}}</span><small>{{item.steps.length}} {{item.steps.length===1?'step':'steps'}}</small></button>
        <button class="action-example" :disabled="noWork||editing" @click="openEditor(null,true)">Use focus starter</button>
      </aside>
      <section class="action-pane" aria-label="Recipe details">
        <template v-if="editing">
          <h2>{{editingRecipe?'Edit recipe':'New recipe'}}</h2>
          <RecipeEditor :key="editorKey" :recipe="editingRecipe" :example="example" :busy="busy" @save="save" @cancel="editing=false"/>
        </template>
        <template v-else-if="recipe">
          <div class="action-pane-header">
            <h2 dir="auto">{{recipe.name}}</h2>
            <div class="action-inline-buttons">
              <button :disabled="noWork" @click="openEditor(recipe)">Edit</button>
              <button :disabled="noWork" @click="confirmation='delete'">Delete</button>
            </div>
          </div>
          <ol class="action-steps">
            <li v-for="(step,index) in recipe.steps" :key="index">
              <span class="action-step-index">{{index+1}}</span>
              <div class="action-step-body"><ActionStep :step="step" :review="confirmation==='start'"/></div>
            </li>
          </ol>
          <div v-if="confirmation==='delete'" class="action-confirm">
            <p>Delete this saved recipe? Its run history is kept.</p>
            <button :disabled="noWork" @click="deleteRecipe(recipe.id)">Confirm delete</button>
            <button @click="confirmation=undefined">Cancel</button>
          </div>
          <div v-else-if="confirmation==='start'" class="action-confirm">
            <p>Steps run in order. Buzu asks before opening an app or running an integration tool. A failed step pauses the run.</p>
            <button class="primary" :disabled="noWork||!!activeRun" @click="execute({action:'start',recipeId:recipe.id})">Start run</button>
            <button @click="confirmation=undefined">Cancel</button>
          </div>
          <div v-else class="button-row">
            <button class="primary" :disabled="noWork||!!activeRun" @click="confirmation='start'">Review &amp; run</button>
          </div>
        </template>
        <div v-else class="action-empty">
          <DashboardIcon name="actions"/>
          <h2>{{state?'Make your first recipe':'Loading Actions…'}}</h2>
          <p v-if="state">Put reminders, focus timers, approved apps and integrations in the order you want them to run.</p>
          <button v-if="state" class="primary" :disabled="noWork" @click="openEditor(null)">Create a recipe</button>
        </div>
      </section>
    </div>
    <div v-show="tab==='activity'" class="action-layout">
      <aside class="action-index" aria-label="Recent runs">
        <p v-if="!state?.runs.length" class="group-intro">Completed and stopped runs will appear here.</p>
        <button v-for="item in state?.runs" :key="item.id" :aria-current="item.id===selectedRun?'true':undefined" @click="selectRun(item.id)">
          <span dir="auto">{{item.name}}</span><small>{{statusText[item.status]}}</small>
        </button>
      </aside>
      <section class="action-pane" aria-label="Run details">
        <template v-if="run">
          <div class="action-pane-header">
            <div><h2 dir="auto">{{run.name}}</h2><p class="action-step-description">Started {{contextDate.format(run.startedAt)}}</p></div>
            <span class="action-status" :data-status="run.status" role="status">{{state?.stopping===run.id?'Stopping…':statusText[run.status]}}</span>
          </div>
          <ol class="action-steps" aria-label="Run steps">
            <li v-for="(entry,index) in run.entries" :key="index">
              <span class="action-step-index">{{index+1}}</span>
              <div class="action-step-body"><ActionStep :step="entry.step" :review="entry.status==='approval'||entry.status==='needsReview'"/>
                <div v-if="entry.detail" class="action-result" dir="auto">{{entry.detail}}</div>
                <div v-if="run.status==='approval'&&index===currentStep" class="action-confirm">
                  <template v-if="entry.step.kind==='administratorPowerShell'">
                    <p v-if="adminReview">This request will open Windows PowerShell with administrator rights. Review it before requesting elevation.</p>
                    <p v-else>This PowerShell approval expired. Start a new request from Computer Tools.</p>
                    <template v-if="adminReview?.mode==='command'">
                      <pre class="action-arguments" aria-label="PowerShell command to approve" dir="ltr">{{adminReview.script}}</pre>
                      <p>{{adminReview.keepOpen?'Output stays in the PowerShell window.':'The window closes after the command. Activity shows the exit code.'}}</p>
                    </template>
                  </template>
                  <p v-else>{{entry.step.kind==='openApp'?'Open this application on your computer?':'Check the destination and arguments before approving this tool.'}}</p>
                  <button class="primary" :disabled="noWork||(entry.step.kind==='administratorPowerShell'&&!adminReview)"
                    @click="execute({action:'approve',runId:run.id,step:index})">{{entry.step.kind==='openApp'?'Approve & open':entry.step.kind==='administratorPowerShell'?'Request elevation':'Approve this step'}}</button>
                  <button :disabled="noWork" @click="execute({action:'stop',runId:run.id})">Stop run</button>
                </div>
                <div v-if="run.status==='needsReview'&&index===currentStep" class="action-confirm">
                  <p>{{adminRun?'Check the result in PowerShell before marking this operation complete.':'Verify the result where the step ran. Buzu can continue from the next step after you confirm this one succeeded.'}}</p>
                  <button v-if="confirmation==='verified'" class="primary" :disabled="noWork||!!activeRun" @click="execute({action:'verified',runId:run.id,step:index})">{{adminRun?'Confirm completion':'Confirm completion & continue'}}</button>
                  <button v-else :disabled="noWork||!!activeRun" @click="confirmation='verified'">I verified this step</button>
                </div>
              </div>
              <span class="action-status" :data-status="entry.status">{{statusText[entry.status]}}</span>
            </li>
          </ol>
          <div v-if="run.status==='running'" class="button-row">
            <button :disabled="noWork||state?.stopping===run.id" @click="execute({action:'stop',runId:run.id})">{{adminRun?'Stop tracking':'Stop run'}}</button>
          </div>
          <template v-else-if="run.status!=='approval'">
            <div class="button-row">
              <button v-if="!adminRun&&(run.status==='failed'||run.status==='stopped')" class="primary" :disabled="noWork||!!activeRun" @click="execute({action:'continue',runId:run.id})">Continue from unfinished step</button>
              <template v-if="confirmation==='forget'">
                <button :disabled="noWork" @click="execute({action:'forget',runId:run.id})">Confirm remove history</button>
                <button @click="confirmation=undefined">Cancel</button>
              </template>
              <button v-else :disabled="noWork" @click="confirmation='forget'">Remove from history</button>
            </div>
          </template>
        </template>
        <div v-else class="action-empty"><DashboardIcon name="actions"/><h2>No runs yet</h2><button @click="show('recipes')">Browse recipes</button></div>
      </section>
    </div>
    <div class="button-row action-integrations">
      <button @click="$emit('integrations')">Manage integrations</button>
      <button @click="$emit('computer')">Manage approved apps</button>
    </div>
  </div>
</template>
