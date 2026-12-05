<script setup lang="ts">
  import { onBeforeUnmount, onMounted, ref } from 'vue';
  import * as Y from 'yjs';
  import { WebsocketProvider } from 'y-websocket';
  import { wsApi } from '@infrastructure/http/api';
  import { ApiError, apiWsBase } from '@infrastructure/http/client';

  const props = defineProps<{ docId: string; userName: string }>();
  const emit = defineEmits<{ save: [content: string] }>();

  const text = ref('');
  const status = ref<'connecting' | 'connected' | 'disconnected'>('connecting');
  const peers = ref<string[]>([]);
  const error = ref('');
  const synced = ref(false);
  const textarea = ref<HTMLTextAreaElement | null>(null);

  let doc: Y.Doc | null = null;
  let provider: WebsocketProvider | null = null;
  let ytext: Y.Text | null = null;

  function updatePeers() {
    if (!provider) return;
    const names: string[] = [];
    provider.awareness.getStates().forEach((state) => {
      const user = (state as { user?: { name?: string } }).user;
      if (user?.name) names.push(user.name);
    });
    peers.value = [...new Set(names)];
  }

  function onInput(event: Event) {
    if (!doc || !ytext) return;
    const value = (event.target as HTMLTextAreaElement).value;
    doc.transact(() => {
      ytext!.delete(0, ytext!.length);
      ytext!.insert(0, value);
    });
  }

  onMounted(async () => {
    try {
      const { ticket } = await wsApi.ticket(props.docId);
      doc = new Y.Doc();
      ytext = doc.getText('markdown');
      provider = new WebsocketProvider(apiWsBase(), `documents/${props.docId}`, doc, {
        params: { ticket },
      });
      provider.awareness.setLocalStateField('user', {
        name: props.userName || '匿名成员',
        color: '#e86f4f',
      });
      provider.on('status', (event: { status: string }) => {
        status.value = event.status === 'connected' ? 'connected' : 'disconnected';
      });
      provider.on('sync', (isSynced: boolean) => {
        synced.value = isSynced;
        if (isSynced && ytext) {
          text.value = ytext.toString();
          updatePeers();
        }
      });
      ytext.observe(() => {
        if (ytext) text.value = ytext.toString();
      });
      provider.awareness.on('change', updatePeers);
      updatePeers();
      setTimeout(() => textarea.value?.focus(), 300);
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '无法连接实时协作';
      status.value = 'disconnected';
    }
  });

  onBeforeUnmount(() => {
    provider?.destroy();
    doc?.destroy();
    provider = null;
    doc = null;
  });
</script>

<template>
  <section class="collab">
    <div class="collab-head">
      <div>
        <strong>实时协作</strong>
        <span class="status" :class="status">
          {{ status === 'connected' ? '已连接' : status === 'connecting' ? '连接中…' : '未连接' }}
        </span>
      </div>
      <div class="peers">
        <span v-for="name in peers" :key="name" class="peer">{{ name }}</span>
      </div>
    </div>
    <p v-if="error" class="error">{{ error }}</p>
    <p v-else-if="!synced" class="hint">正在同步文档…</p>
    <textarea
      ref="textarea"
      :value="text"
      class="collab-text"
      spellcheck="false"
      placeholder="在这里与其他成员同时编辑 Markdown…"
      @input="onInput"
    />
    <div class="collab-actions">
      <span class="hint">内容每 30 秒自动回写为一个协作版本；也可以立即保存。</span>
      <button type="button" @click="emit('save', text)">保存协作内容</button>
    </div>
  </section>
</template>

<style scoped>
  .collab {
    padding: 1.2rem;
    border: 1px solid rgb(23 27 37 / 8%);
    border-radius: 1rem;
    background: #fff;
  }
  .collab-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.6rem;
    margin-bottom: 0.7rem;
  }
  .collab-head strong {
    font-size: 0.95rem;
  }
  .status {
    margin-left: 0.5rem;
    color: #9ca3af;
    font-size: 0.72rem;
  }
  .status.connected {
    color: #047857;
  }
  .status.disconnected {
    color: #b91c1c;
  }
  .peers {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
  }
  .peer {
    padding: 0.15rem 0.4rem;
    border-radius: 999px;
    background: #fff1ec;
    color: #b43c1f;
    font-size: 0.68rem;
  }
  .collab-text {
    width: 100%;
    min-height: 18rem;
    padding: 0.8rem;
    border: 1px solid #e5e7eb;
    border-radius: 0.7rem;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 0.82rem;
    line-height: 1.6;
    outline: none;
    resize: vertical;
  }
  .collab-text:focus {
    border-color: #e86f4f;
    box-shadow: 0 0 0 3px rgb(232 111 79 / 12%);
  }
  .collab-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.6rem;
    margin-top: 0.6rem;
  }
  .collab-actions button {
    padding: 0.55rem 0.8rem;
    border: 0;
    border-radius: 0.6rem;
    background: #171b25;
    color: #fff;
    font: inherit;
    font-size: 0.8rem;
    font-weight: 600;
    cursor: pointer;
  }
  .hint,
  .error {
    margin: 0;
    color: #9ca3af;
    font-size: 0.72rem;
  }
  .error {
    color: #b91c1c;
  }
</style>
