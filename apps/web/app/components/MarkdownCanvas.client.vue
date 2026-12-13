<script setup lang="ts">
  import { onBeforeUnmount, onMounted, ref, watch } from 'vue';
  import { Editor, defaultValueCtx, editorViewCtx, rootCtx } from '@milkdown/kit/core';
  import {
    commonmark,
    toggleStrongCommand,
    wrapInBulletListCommand,
    wrapInOrderedListCommand,
  } from '@milkdown/kit/preset/commonmark';
  import { gfm, insertTableCommand } from '@milkdown/kit/preset/gfm';
  import { history } from '@milkdown/kit/plugin/history';
  import { listener, listenerCtx } from '@milkdown/kit/plugin/listener';
  import { collab as collabPlugin, collabServiceCtx } from '@milkdown/plugin-collab';
  import { callCommand, getMarkdown, insert, replaceAll } from '@milkdown/kit/utils';
  import { TextSelection } from '@milkdown/kit/prose/state';
  import {
    addColumnAfter,
    addColumnBefore,
    addRowAfter,
    addRowBefore,
    deleteColumn,
    deleteRow,
    deleteTable,
    mergeCells,
    splitCell,
  } from '@milkdown/kit/prose/tables';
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
  const markdownOpen = ref(false);
  const markdownDraft = ref('');
  const tableOpen = ref(false);
  const tableCols = ref(3);
  const tableRows = ref(3);
  const mathOpen = ref(false);
  const mathDraft = ref('\\frac{1}{2}');
  const mathDisplay = ref(false);
  const tableMenu = ref<{ x: number; y: number } | null>(null);

  let ydoc: Y.Doc | null = null;
  let provider: WebsocketProvider | null = null;
  let activeViewElement: HTMLElement | null = null;
  let tableConverting = false;

  function updatePeers() {
    if (!provider) return;
    const names: string[] = [];
    provider.awareness.getStates().forEach((state) => {
      const user = (state as { user?: { name?: string } }).user;
      if (user?.name) names.push(user.name);
    });
    peers.value = [...new Set(names)];
  }

  function applyInsertTable() {
    const editor = get();
    if (!editor) return;
    const col = Math.min(Math.max(tableCols.value, 1), 12);
    const row = Math.min(Math.max(tableRows.value, 1), 50);
    editor.action(callCommand(insertTableCommand.key, { row, col }));
    tableOpen.value = false;
  }

  function applyInsertMath() {
    let value = mathDraft.value.trim();
    let display = mathDisplay.value || value.includes('\n');
    if (value.startsWith('$$') && value.endsWith('$$')) {
      display = true;
      value = value.slice(2, -2).trim();
    } else if (value.startsWith('$') && value.endsWith('$')) {
      value = value.slice(1, -1).trim();
    }
    if (!value) return;
    const editor = get();
    if (!editor) return;
    editor.action((ctx) => {
      const view = ctx.get(editorViewCtx);
      const { state } = view;
      const node = display
        ? state.schema.nodes.math_block?.create({ value })
        : state.schema.nodes.math_inline?.create(null, state.schema.text(value));
      if (!node) return;
      view.dispatch(state.tr.replaceSelectionWith(node));
    });
    mathOpen.value = false;
  }

  function insertMarkdown() {
    const text = markdownDraft.value.trim();
    if (!text) return;
    const editor = get();
    if (!editor) return;
    editor.action(insert(text));
    markdownDraft.value = '';
    markdownOpen.value = false;
  }

  function runCommand(command: { key: Parameters<typeof callCommand>[0] }) {
    const editor = get();
    if (!editor) return;
    editor.action(callCommand(command.key));
  }

  function normalizeTypedMath() {
    const editor = get();
    if (!editor) return;
    editor.action((ctx) => {
      const view = ctx.get(editorViewCtx);
      const { state } = view;
      if (!state.selection.empty) return;
      const from = state.selection.from;
      const before = state.doc.textBetween(Math.max(0, from - 300), from, '\n', '\n');
      const block = before.match(/\$\$([\s\S]+?)\$\$(\s*)$/);
      if (block && state.selection.$from.parent.type.name === 'paragraph') {
        const end = from - (block[2]?.length ?? 0);
        const start = end - (block[1]?.length ?? 0) - 4;
        const node = state.schema.nodes.math_block?.create({ value: (block[1] ?? '').trim() });
        if (node) {
          view.dispatch(state.tr.replaceWith(start, end, node));
          return;
        }
      }
      const match = before.match(/\$([^$\n]+)\$(\s*)$/);
      if (!match) return;
      const end = from - (match[2]?.length ?? 0);
      const start = end - (match[1]?.length ?? 0) - 2;
      const node = state.schema.nodes.math_inline?.create(null, state.schema.text(match[1] ?? ''));
      if (!node) return;
      view.dispatch(state.tr.replaceWith(start, end, node));
    });
  }

  function looksLikeMarkdown(text: string) {
    const table = /(^|\n)\s*\|.*\|\s*(\n|$)/.test(text) && /\|\s*:?-{3,}/.test(text);
    const math = /\$\$?[\s\S]+?\$\$?/.test(text);
    return table || math;
  }

  function onEditorKeydown(event: KeyboardEvent) {
    if (event.key !== 'Enter' || event.shiftKey || tableConverting) return;
    const editor = get();
    if (!editor) return;
    editor.action((ctx) => {
      const view = ctx.get(editorViewCtx);
      const { state } = view;
      const { $from } = state.selection;
      if (!$from.parent.type.name.includes('paragraph')) return;
      const text = $from.parent.textContent.trim();
      const match = text.match(/^\|(.+)\|$/);
      if (!match) return;
      const cells = (match[1] ?? '').split('|').map((cell) => cell.trim());
      if (cells.length < 2 || cells.some((cell) => cell === '---')) return;
      event.preventDefault();
      event.stopPropagation();
      tableConverting = true;
      window.setTimeout(() => {
        tableConverting = false;
      }, 300);
      const separator = `| ${cells.map(() => '---').join(' | ')} |`;
      const emptyRow = `| ${cells.map(() => ' ').join(' | ')} |`;
      const markdown = `${text}\n${separator}\n${emptyRow}`;
      const start = $from.before();
      const end = $from.after();
      view.dispatch(state.tr.delete(start, end));
      insert(markdown)(ctx);
    });
  }

  function attachViewListeners(dom: HTMLElement) {
    if (activeViewElement === dom) return;
    detachViewListeners();
    activeViewElement = dom;
    dom.addEventListener('paste', onEditorPaste);
    dom.addEventListener('input', onEditorInput);
    dom.addEventListener('keydown', onEditorKeydown, true);
  }

  function detachViewListeners() {
    if (!activeViewElement) return;
    activeViewElement.removeEventListener('paste', onEditorPaste);
    activeViewElement.removeEventListener('input', onEditorInput);
    activeViewElement.removeEventListener('keydown', onEditorKeydown, true);
    activeViewElement = null;
  }

  function onEditorInput(event: Event) {
    if (!(event.target as HTMLElement).closest('.ProseMirror')) return;
    window.setTimeout(normalizeTypedMath, 0);
  }

  function onEditorPaste(event: ClipboardEvent) {
    if (!(event.target as HTMLElement).closest('.ProseMirror')) return;
    const text = event.clipboardData?.getData('text/plain') ?? '';
    if (!text || !looksLikeMarkdown(text)) return;
    event.preventDefault();
    const editor = get();
    editor?.action(insert(text));
  }

  function openTableMenu(event: MouseEvent) {
    const cell = (event.target as HTMLElement).closest('td,th');
    if (!cell || !props.editable) return;
    event.preventDefault();
    event.stopPropagation();
    const editor = get();
    if (!editor) return;
    editor.action((ctx) => {
      const view = ctx.get(editorViewCtx);
      const pos = view.posAtDOM(cell, 0);
      view.dispatch(view.state.tr.setSelection(TextSelection.near(view.state.doc.resolve(pos))));
    });
    tableMenu.value = {
      x: Math.min(event.clientX, window.innerWidth - 230),
      y: Math.min(event.clientY, window.innerHeight - 280),
    };
  }

  function tableAction(action: string) {
    const editor = get();
    if (!editor) return;
    editor.action((ctx) => {
      const view = ctx.get(editorViewCtx);
      const { state } = view;
      const dispatch = view.dispatch.bind(view);
      switch (action) {
        case 'row-before':
          addRowBefore(state, dispatch);
          break;
        case 'row-after':
          addRowAfter(state, dispatch);
          break;
        case 'col-before':
          addColumnBefore(state, dispatch);
          break;
        case 'col-after':
          addColumnAfter(state, dispatch);
          break;
        case 'delete-row':
          deleteRow(state, dispatch);
          break;
        case 'delete-col':
          deleteColumn(state, dispatch);
          break;
        case 'delete-table':
          deleteTable(state, dispatch);
          break;
        case 'merge-cells':
          mergeCells(state, dispatch);
          break;
        case 'split-cell':
          splitCell(state, dispatch);
          break;
      }
    });
    tableMenu.value = null;
  }

  function connectCollab() {
    if (collabConnected.value || !props.collab || !props.docId || !ydoc || !provider) return;
    const editor = get();
    if (!editor) return;
    // 协作初始化重序列化会触发 markdownUpdated，屏蔽本次同步以防止零编辑自动写回破坏原文保真。
    syncing.value = true;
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
      window.requestAnimationFrame(() => {
        syncing.value = false;
      });
      window.setTimeout(() => {
        const current = get();
        current?.action((ctx) => {
          attachViewListeners(ctx.get(editorViewCtx).dom);
        });
      }, 0);
    } catch (cause) {
      syncing.value = false;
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
          const view = mountedCtx.get(editorViewCtx);
          if (!props.editable) {
            view.setProps({ editable: () => false });
          }
          attachViewListeners(view.dom);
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
    document.addEventListener('pointerdown', closeMenus);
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

  function closeMenus() {
    tableMenu.value = null;
  }

  onBeforeUnmount(() => {
    document.removeEventListener('pointerdown', closeMenus);
    detachViewListeners();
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
  <div class="markdown-editor" :class="{ 'is-loading': !ready }" @contextmenu="openTableMenu">
    <div v-if="props.editable || (props.collab && props.docId)" class="editor-topbar">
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
        <button type="button" title="加粗" @click="runCommand(toggleStrongCommand)">
          <strong>B</strong>
        </button>
        <button type="button" title="无序列表" @click="runCommand(wrapInBulletListCommand)">
          • 列表
        </button>
        <button type="button" title="有序列表" @click="runCommand(wrapInOrderedListCommand)">
          1. 列表
        </button>
        <button type="button" title="插入表格" @click="tableOpen = !tableOpen">▦ 表格</button>
        <button type="button" title="插入任意 LaTeX 公式" @click="mathOpen = !mathOpen">
          ƒ 公式
        </button>
        <button
          type="button"
          title="粘贴 Markdown 表格或公式"
          @click="markdownOpen = !markdownOpen"
        >
          MD
        </button>
      </div>
      <div v-if="tableOpen && props.editable" class="insert-panel">
        <span>表格</span>
        <label>列 <input v-model.number="tableCols" type="number" min="1" max="12" /></label>
        <label>行 <input v-model.number="tableRows" type="number" min="1" max="50" /></label>
        <button type="button" @click="applyInsertTable">插入</button>
        <button type="button" @click="tableOpen = false">取消</button>
      </div>
      <div v-if="mathOpen && props.editable" class="insert-panel math-panel">
        <span>LaTeX</span>
        <textarea
          v-model="mathDraft"
          rows="2"
          placeholder="\frac{1}{2}、$x^2$ 或 $$a^2+b^2=c^2$$"
        />
        <label class="display-toggle"><input v-model="mathDisplay" type="checkbox" /> 块级</label>
        <button type="button" @click="applyInsertMath">插入</button>
        <button type="button" @click="mathOpen = false">取消</button>
      </div>
      <div v-if="markdownOpen && props.editable" class="markdown-insert">
        <textarea
          v-model="markdownDraft"
          rows="4"
          placeholder="粘贴 Markdown 表格或 LaTeX 公式，例如：&#10;| 名称 | 说明 |&#10;| --- | --- |&#10;| A | B |&#10;&#10;或 $E=mc^2$ / $$a^2+b^2=c^2$$"
        />
        <div>
          <button type="button" class="insert-primary" @click="insertMarkdown">插入</button>
          <button type="button" @click="markdownOpen = false">取消</button>
        </div>
      </div>
    </div>
    <Milkdown />
    <Teleport to="body">
      <div
        v-if="tableMenu"
        class="table-context"
        :style="{ left: `${tableMenu.x}px`, top: `${tableMenu.y}px` }"
        @pointerdown.stop
      >
        <button type="button" @click="tableAction('row-before')">上方插入行</button>
        <button type="button" @click="tableAction('row-after')">下方插入行</button>
        <button type="button" @click="tableAction('col-before')">左侧插入列</button>
        <button type="button" @click="tableAction('col-after')">右侧插入列</button>
        <span class="ctx-sep" />
        <button type="button" @click="tableAction('delete-row')">删除当前行</button>
        <button type="button" @click="tableAction('delete-col')">删除当前列</button>
        <span class="ctx-sep" />
        <button type="button" @click="tableAction('merge-cells')">合并选中单元格</button>
        <button type="button" @click="tableAction('split-cell')">拆分单元格</button>
        <button type="button" class="danger" @click="tableAction('delete-table')">删除表格</button>
      </div>
    </Teleport>
  </div>
</template>

<style scoped>
  .markdown-editor {
    min-height: 24rem;
  }

  .editor-topbar {
    position: sticky;
    z-index: 20;
    top: 62px;
    padding: 0.9rem 1.4rem 0.55rem;
    margin: -1.4rem -1.4rem 0.8rem;
    border-bottom: 1px solid #f1eee9;
    border-radius: 1.2rem 1.2rem 0 0;
    background: rgb(255 255 255 / 96%);
    backdrop-filter: blur(10px);
  }

  .collab-strip {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.45rem;
    padding: 0 0 0.7rem;
    margin-bottom: 0.5rem;
    border-bottom: 1px solid #f3f1ec;
    color: #9ca0a8;
    font-size: 0.68rem;
  }

  .editor-tools {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
    padding: 0;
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

  .insert-panel {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.45rem;
    padding: 0.5rem;
    margin-bottom: 0.6rem;
    border: 1px solid #ece8e1;
    border-radius: 8px;
    background: #fbfaf8;
    color: var(--muted-ink);
    font-size: 0.7rem;
  }

  .insert-panel input[type='number'] {
    width: 3.2rem;
    padding: 0.2rem 0.3rem;
    border: 1px solid #e7e3dc;
    border-radius: 4px;
    background: #fff;
  }

  .insert-panel label {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
  }
  .insert-panel button {
    padding: 0.25rem 0.5rem;
    border: 1px solid #e7e3dc;
    border-radius: 5px;
    background: #fff;
    font: inherit;
    font-size: 0.68rem;
    cursor: pointer;
  }
  .math-panel {
    align-items: flex-start;
  }
  .math-panel textarea {
    width: 100%;
    padding: 0.45rem;
    border: 1px solid #e7e3dc;
    border-radius: 5px;
    font:
      0.72rem/1.5 ui-monospace,
      SFMono-Regular,
      Menlo,
      monospace;
    resize: vertical;
  }
  .display-toggle {
    white-space: nowrap;
  }
  .table-context {
    position: fixed;
    z-index: 100;
    display: grid;
    min-width: 170px;
    padding: 0.3rem;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: #fff;
    box-shadow: 0 16px 50px rgb(23 27 37 / 16%);
  }
  .table-context button {
    padding: 0.42rem 0.55rem;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--ink-soft);
    font: inherit;
    font-size: 0.72rem;
    text-align: left;
    cursor: pointer;
  }
  .table-context button:hover {
    background: #faf9f6;
  }
  .table-context button.danger {
    color: #b42318;
  }
  .ctx-sep {
    height: 1px;
    margin: 0.25rem 0.3rem;
    background: #f1eee9;
  }
  .markdown-insert {
    display: grid;
    gap: 0.4rem;
    padding: 0.55rem;
    margin-bottom: 0.6rem;
    border: 1px solid #ece8e1;
    border-radius: 8px;
    background: #fbfaf8;
  }

  .markdown-insert textarea {
    width: 100%;
    padding: 0.5rem;
    border: 1px solid #e7e3dc;
    border-radius: 6px;
    background: #fff;
    color: var(--ink);
    font:
      0.72rem/1.6 ui-monospace,
      SFMono-Regular,
      Menlo,
      monospace;
    resize: vertical;
  }

  .markdown-insert div {
    display: flex;
    gap: 0.35rem;
  }

  .markdown-insert button {
    padding: 0.25rem 0.55rem;
    border: 1px solid #e7e3dc;
    border-radius: 5px;
    background: #fff;
    color: var(--ink-soft);
    font: inherit;
    font-size: 0.68rem;
    cursor: pointer;
  }

  .markdown-insert .insert-primary {
    border-color: var(--accent);
    background: var(--accent);
    color: #fff;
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

  .markdown-editor :deep(.ProseMirror table) {
    width: 100%;
    border-collapse: collapse;
    margin: 1rem 0;
    font-size: 0.92rem;
  }

  .markdown-editor :deep(.ProseMirror th),
  .markdown-editor :deep(.ProseMirror td) {
    padding: 0.28rem 0.55rem !important;
    border: 1px solid #e8e4dc;
    vertical-align: top;
    line-height: 1.4;
  }

  .markdown-editor :deep(.ProseMirror th) {
    background: #faf8f4;
    font-weight: 650;
  }

  .markdown-editor :deep(.ProseMirror th p),
  .markdown-editor :deep(.ProseMirror td p) {
    margin: 0 !important;
    line-height: 1.4 !important;
  }

  .markdown-editor :deep(.ProseMirror th .ProseMirror-trailingBreak),
  .markdown-editor :deep(.ProseMirror td .ProseMirror-trailingBreak) {
    display: none;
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
