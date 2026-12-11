<script setup lang="ts">
// The island's notification bell: the last ten reminders and notices, newest
// first, grouped by day. Native keeps only ten and deletes older ones.
import {computed} from 'vue';
import IslandIcon from './IslandIcon.vue';
import {inboxGroups, noticeTime} from './islandInbox';
import type {Inbox} from './contextClient';

const props = defineProps<{inbox: Inbox | null | undefined}>();
const emit = defineEmits<{(e: 'action', action: 'snooze' | 'dismiss' | 'read', id: number): void; (e: 'all', action: 'readAll' | 'clearAll'): void; (e: 'settings'): void}>();
const groups = computed(() => inboxGroups(props.inbox?.items ?? []));
</script>

<template>
  <div class="island-inbox">
    <div class="island-section-heading">
      <h1>Notifications</h1>
      <div class="inbox-heading-actions">
        <button v-if="inbox?.unread" type="button" class="text-button" @click="emit('all','readAll')">Mark all read</button>
        <button v-if="inbox?.items.length" type="button" class="text-button" @click="emit('all','clearAll')">Clear</button>
      </div>
    </div>
    <p v-if="inbox?.error" class="inbox-empty" role="alert">{{inbox.error}}</p>
    <div v-else-if="!inbox?.items.length" class="inbox-empty">
      <span class="inbox-empty-icon" aria-hidden="true"><IslandIcon name="bell"/></span>
      <strong>You're all caught up</strong>
      <small>Reminders and notices show up here. Buzu keeps the last 10.</small>
    </div>
    <section v-for="group in groups" v-else :key="group.label" class="inbox-group" :aria-label="group.label">
      <h2>{{group.label}}</h2>
      <article v-for="notice in group.items" :key="notice.id" class="inbox-item" :class="{unread:!notice.read,reminder:notice.reminder}">
        <span class="inbox-icon" aria-hidden="true"><IslandIcon :name="notice.reminder?'bell':'chat'"/></span>
        <div class="inbox-text">
          <div class="inbox-meta"><span dir="auto">{{notice.reminder?'Reminder':notice.source}}</span><time :datetime="new Date(notice.createdAt).toISOString()">{{noticeTime(notice.createdAt)}}</time></div>
          <strong dir="auto" :title="notice.title">{{notice.title}}</strong>
          <small v-if="notice.detail" dir="auto">{{notice.detail}}</small>
          <div class="inbox-actions">
            <template v-if="notice.reminder&&!notice.read">
              <button type="button" class="text-button" @click="emit('action','snooze',notice.id)">Snooze 10m</button>
              <button type="button" class="text-button" @click="emit('action','dismiss',notice.id)">Done</button>
            </template>
            <template v-else>
              <button v-if="!notice.read" type="button" class="text-button" @click="emit('action','read',notice.id)">Mark read</button>
              <button type="button" class="text-button" :aria-label="`Remove ${notice.title}`" @click="emit('action','dismiss',notice.id)">Remove</button>
            </template>
          </div>
        </div>
      </article>
    </section>
    <button type="button" class="inbox-settings text-button" @click="emit('settings')">Notification settings</button>
  </div>
</template>

<style scoped>
.island-inbox { display: grid; gap: 8px; padding: 2px 2px 6px; }
.inbox-heading-actions { display: flex; gap: 12px; }
.inbox-group { display: grid; gap: 6px; }
.inbox-group h2 { margin: 4px 2px 0; font-size: 10.5px; font-weight: 650; letter-spacing: .04em; text-transform: uppercase; color: var(--panel-muted); }
.inbox-item { display: grid; grid-template-columns: 30px 1fr; gap: 10px; padding: 9px 10px; border-radius: 14px; background: color-mix(in srgb, var(--surface-text) 5%, transparent); border: 1px solid color-mix(in srgb, var(--surface-text) 8%, transparent); animation: inbox-in .32s cubic-bezier(.2,1.3,.4,1) both; }
.inbox-item.unread { background: rgb(214 168 86 / .09); border-color: rgb(214 168 86 / .28); }
.inbox-icon { display: grid; place-items: center; width: 30px; height: 30px; border-radius: 10px; background: rgb(124 92 255 / .22); color: color-mix(in srgb, #8b6cff 65%, var(--surface-text)); }
.inbox-item.reminder .inbox-icon { background: rgb(214 168 86 / .2); color: var(--panel-gold); }
.inbox-icon :deep(svg) { width: 15px; height: 15px; }
.inbox-text { min-width: 0; display: grid; gap: 2px; }
.inbox-meta { display: flex; justify-content: space-between; gap: 8px; font-size: 10.5px; color: var(--panel-muted); }
.inbox-meta span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.inbox-text strong { font-size: 12.5px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.inbox-text small { font-size: 11.5px; color: var(--panel-muted); display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; overflow: hidden; }
.inbox-actions { display: flex; gap: 12px; margin-top: 3px; margin-inline-start: -6px; }
.inbox-empty { display: grid; justify-items: center; gap: 4px; padding: 22px 8px; text-align: center; color: var(--panel-muted); }
.inbox-empty strong { color: var(--surface-text); font-size: 13px; }
.inbox-empty-icon { display: grid; place-items: center; width: 38px; height: 38px; border-radius: 50%; background: color-mix(in srgb, var(--surface-text) 8%, transparent); }
.inbox-empty-icon :deep(svg) { width: 18px; height: 18px; }
.inbox-settings { justify-self: center; font-size: 11px; opacity: .8; }
@keyframes inbox-in { from { opacity: 0; transform: translateY(6px) scale(.98); } }
@media (prefers-reduced-motion: reduce) { .inbox-item { animation: none; } }
:global(.reduce-motion) .inbox-item { animation: none; }
</style>
