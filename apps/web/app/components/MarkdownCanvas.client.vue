<script setup lang="ts">
  import { onBeforeUnmount, onMounted, ref, watch } from 'vue';
  import { Editor, defaultValueCtx, editorViewCtx, rootCtx } from '@milkdown/kit/core';
  import { commonmark } from '@milkdown/kit/preset/commonmark';
  import { gfm, insertTableCommand } from '@milkdown/kit/preset/gfm';
  import { history } from '@milkdown/kit/plugin/history';
  import { listener, listenerCtx } from '@milkdown/kit/plugin/listener';
  import { collab as collabPlugin, collabServiceCtx } from '@milkdown/plugin-collab';
  import { callCommand, getMarkdown, insert, replaceAll } from '@milkdown/kit/utils';
  import { math } from '@milkdown/plugin-math';
  import { Milkdown, useEditor } from '@milkdown/vue';
  import * as Y from 'yjs';
  import { WebsocketProvider } from 'y-websocket';
  import { wsApi } from '@infrastructure/http/api';
  import { ApiError, apiWsBase } from '@infrastructure/http/client';
  import '@milkdown/kit/prose/view/style/prosemirror.css';
  import '@milkdown/kit/prose/tables/style/tables.css';

  const props = withDefaults(
    defineProps<{
      modelValue: string;
      editable?: boolean;
      docId?: string;
      userName?: string;
      collab?: boolean;
    }>(),
    { editable: true, collab: true, docId: '', userName: '' }
  );

  const emit = defineEmits<{
    'update:modelValue': [value: string];
    change: [value: string];
    ready: [];
  }>();

  const syncing = ref(false);
  const ready = ref(false);
  const collabConnected = ref(false);
  const collabError = ref('');
  const peers = ref<string[]>([]);

  let ydoc: Y.Doc | null = null;
  let provider: WebsocketProvider | null = null;

  function updatePeers() {
    if (!provider) return;
    const names: string[] = [];
    provider.awareness.getStates().forEach((state) => {
      const user = (state as { user?: { name?: string } }).user;
      if (user?.name) names.push(user.name);
    });
    peers.value = [...new Set(names)];
  }

  function insertTable() {
    const editor = get();
    if (!editor) return;
    editor.action(callCommand(insertTableCommand.key, { row: 3, col: 3 }));
  }

  function insertMath() {
    const editor = get();
    if (!editor) return;
    editor.action(insert('$E = mc^2$', true));
  }

  function connectCollab() {
    if (collabConnected.value || !props.collab || !props.docId || !ydoc || !provider) return;
    const editor = get();
    if (!editor) return;
    try {
      editor.action((ctx) => {
        const service = ctx.get(collabServiceCtx);
        service
          .bindDoc(ydoc!)
          .setAwareness(provider!.awareness)
          .applyTemplate(props.modelValue)
          .connect();
      });
      collabConnected.value = true;
    } catch (cause) {
      collabError.value = cause instanceof Error ? cause.message : '实时协作初始化失败';
    }
  }

  const { get } = useEditor((root) =>
    Editor.make()
      .config((ctx) => {
        ctx.set(rootCtx, root);
        ctx.set(defaultValueCtx, props.modelValue);
        ctx.get(listenerCtx).markdownUpdated((_ctx, markdown) => {
          if (syncing.value) return;
          emit('update:modelValue', markdown);
          emit('change', markdown);
        });
        ctx.get(listenerCtx).mounted((mountedCtx) => {
          if (!props.editable) {
            mountedCtx.get(editorViewCtx).setProps({ editable: () => false });
          }
          connectCollab();
        });
      })
      .use(commonmark)
      .use(gfm)
      .use(history)
      .use(listener)
      .use(collabPlugin)
      .use(math)
  );

  onMounted(async () => {
    ready.value = true;
    emit('ready');
    if (!props.collab || !props.docId) return;
    try {
      const { ticket } = await wsApi.ticket(props.docId);
      ydoc = new Y.Doc();
      provider = new WebsocketProvider(apiWsBase(), `documents/${props.docId}`, ydoc, {
        params: { ticket },
      });
      provider.awareness.setLocalStateField('user', {
        name: props.userName || '匿名成员',
        color: '#e86f4f',
      });
      provider.on('status', (event: { status: string }) => {
        if (event.status === 'disconnected') collabConnected.value = false;
      });
      provider.on('sync', () => {
        updatePeers();
        connectCollab();
      });
      provider.awareness.on('change', updatePeers);
      updatePeers();
      connectCollab();
    } catch (cause) {
      collabError.value = cause instanceof ApiError ? cause.message : '无法连接实时协作';
    }
  });

  onBeforeUnmount(() => {
    provider?.destroy();
    ydoc?.destroy();
    provider = null;
    ydoc = null;
  });

  watch(
    () => props.modelValue,
    (value) => {
      if (collabConnected.value) return;
      const editor = get();
      if (!editor) return;
      const current = editor.action(getMarkdown());
      if (current === value) return;
      syncing.value = true;
      editor.action(replaceAll(value, true));
      requestAnimationFrame(() => {
        syncing.value = false;
      });
    },
    { flush: 'post' }
  );
</script>

<template>
  <div class="markdown-editor" :class="{ 'is-loading': !ready }">
    <div v-if="props.collab && props.docId" class="collab-strip">
      <span class="live-dot" :class="{ online: collabConnected }" />
      <span class="live-label">
        {{ collabConnected ? '实时协作已连接' : '正在连接实时协作…' }}
      </span>
      <span v-if="collabError" class="collab-error">{{ collabError }}</span>
      <span class="peer-list">
        <span v-for="name in peers" :key="name" class="peer">{{ name }}</span>
      </span>
    </div>
    <div v-if="props.editable" class="editor-tools">
      <button type="button" title="插入 3×3 表格" @click="insertTable">▦ 表格</button>
      <button type="button" title="插入行内公式" @click="insertMath">ƒ 公式</button>
    </div>
    <Milkdown />
  </div>
</template>

<style scoped>
  .markdown-editor {
    min-height: 24rem;
  }

  .collab-strip {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.45rem;
    padding: 0 0 0.85rem;
    margin-bottom: 0.6rem;
    border-bottom: 1px solid #f1eee9;
    color: #9ca0a8;
    font-size: 0.68rem;
  }

  .editor-tools {
    display: flex;
    gap: 0.3rem;
    padding: 0 0 0.6rem;
  }

  .editor-tools button {
    padding: 0.25rem 0.5rem;
    border: 1px solid #ece8e1;
    border-radius: 6px;
    background: #fff;
    color: #6b7280;
    font: inherit;
    font-size: 0.68rem;
    cursor: pointer;
  }

  .editor-tools button:hover {
    border-color: var(--accent);
    color: var(--accent);
  }

  .live-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: #c6c9cf;
  }

  .live-dot.online {
    background: #0f766e;
    box-shadow: 0 0 0 3px rgb(15 118 110 / 12%);
  }

  .live-label {
    color: #6b7280;
  }

  .collab-error {
    color: #b42318;
  }

  .peer-list {
    display: inline-flex;
    flex-wrap: wrap;
    gap: 0.25rem;
    margin-left: auto;
  }

  .peer {
    padding: 0.12rem 0.4rem;
    border-radius: 999px;
    background: #fff1ec;
    color: #b44a31;
    font-size: 0.62rem;
  }

  .markdown-editor :deep(.milkdown) {
    min-height: 24rem;
  }

  .markdown-editor :deep(.ProseMirror) {
    min-height: 24rem;
    padding: 0.25rem 0;
    color: #1f2937;
    font-size: 1rem;
    line-height: 1.85;
    outline: none;
  }

  .markdown-editor :deep(.ProseMirror h1) {
    margin: 1.6rem 0 0.8rem;
    font-size: 1.8rem;
    letter-spacing: -0.03em;
  }

  .markdown-editor :deep(.ProseMirror h2) {
    margin: 1.4rem 0 0.7rem;
    font-size: 1.4rem;
  }

  .markdown-editor :deep(.ProseMirror h3) {
    margin: 1.2rem 0 0.6rem;
    font-size: 1.15rem;
  }

  .markdown-editor :deep(.ProseMirror strong) {
    font-weight: 700;
  }

  .markdown-editor :deep(.ProseMirror em) {
    font-style: italic;
  }

  .markdown-editor :deep(.ProseMirror p) {
    margin: 0.55rem 0;
  }

  .markdown-editor :deep(.ProseMirror ul),
  .markdown-editor :deep(.ProseMirror ol) {
    padding-left: 1.5rem;
    margin: 0.6rem 0;
  }

  .markdown-editor :deep(.ProseMirror ul) {
    list-style: disc outside;
  }

  .markdown-editor :deep(.ProseMirror ol) {
    list-style: decimal outside;
  }

  .markdown-editor :deep(.ProseMirror li) {
    display: list-item;
    margin: 0.2rem 0;
  }

  .markdown-editor :deep(.ProseMirror li > p) {
    margin: 0.15rem 0;
  }

  .markdown-editor :deep(.ProseMirror ul ul) {
    list-style-type: circle;
  }

  .markdown-editor :deep(.ProseMirror ol ol) {
    list-style-type: lower-alpha;
  }

  .markdown-editor :deep(.ProseMirror blockquote) {
    padding-left: 1rem;
    margin: 1rem 0;
    border-left: 3px solid #e5e7eb;
    color: #6b7280;
  }

  .markdown-editor :deep(.ProseMirror code) {
    padding: 0.1rem 0.3rem;
    border-radius: 0.3rem;
    background: #f3f4f6;
    font-size: 0.9em;
  }

  .markdown-editor :deep(.ProseMirror pre) {
    padding: 1rem;
    overflow-x: auto;
    border-radius: 0.8rem;
    background: #171b25;
    color: #f9fafb;
  }

  .markdown-editor :deep(.ProseMirror pre code) {
    padding: 0;
    background: transparent;
  }

  .markdown-editor :deep(.ProseMirror table) {
    width: 100%;
    margin: 1rem 0;
    border-collapse: collapse;
  }

  .markdown-editor :deep(.ProseMirror th),
  .markdown-editor :deep(.ProseMirror td) {
    padding: 0.5rem 0.6rem;
    border: 1px solid #e5e7eb;
    text-align: left;
  }

  .markdown-editor :deep(.ProseMirror img) {
    max-width: 100%;
    border-radius: 0.8rem;
  }

  .markdown-editor :deep(.ProseMirror a) {
    color: #e86f4f;
  }

  .is-loading {
    opacity: 0.4;
  }
</style>
