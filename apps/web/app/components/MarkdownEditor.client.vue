<script setup lang="ts">
  import { onMounted, ref, watch } from 'vue';
  import { Editor, defaultValueCtx, editorViewCtx, rootCtx } from '@milkdown/kit/core';
  import { commonmark } from '@milkdown/kit/preset/commonmark';
  import { gfm } from '@milkdown/kit/preset/gfm';
  import { history } from '@milkdown/kit/plugin/history';
  import { listener, listenerCtx } from '@milkdown/kit/plugin/listener';
  import { getMarkdown, replaceAll } from '@milkdown/kit/utils';
  import { Milkdown, useEditor } from '@milkdown/vue';
  import '@milkdown/kit/prose/view/style/prosemirror.css';
  import '@milkdown/kit/prose/tables/style/tables.css';

  const props = withDefaults(
    defineProps<{
      modelValue: string;
      editable?: boolean;
    }>(),
    { editable: true }
  );

  const emit = defineEmits<{
    'update:modelValue': [value: string];
    change: [value: string];
    ready: [];
  }>();

  const syncing = ref(false);
  const ready = ref(false);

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
        if (!props.editable) {
          ctx.get(listenerCtx).mounted((mountedCtx) => {
            mountedCtx.get(editorViewCtx).setProps({ editable: () => false });
          });
        }
      })
      .use(commonmark)
      .use(gfm)
      .use(history)
      .use(listener)
  );

  onMounted(() => {
    ready.value = true;
    emit('ready');
  });

  watch(
    () => props.modelValue,
    (value) => {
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
    <Milkdown />
  </div>
</template>

<style scoped>
  .markdown-editor {
    min-height: 24rem;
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

  .markdown-editor :deep(.ProseMirror p) {
    margin: 0.55rem 0;
  }

  .markdown-editor :deep(.ProseMirror ul),
  .markdown-editor :deep(.ProseMirror ol) {
    padding-left: 1.5rem;
    margin: 0.6rem 0;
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
