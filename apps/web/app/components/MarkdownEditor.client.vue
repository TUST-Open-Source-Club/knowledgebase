<script setup lang="ts">
  import { MilkdownProvider } from '@milkdown/vue';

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
</script>

<template>
  <MilkdownProvider>
    <MarkdownCanvas
      :model-value="props.modelValue"
      :editable="props.editable"
      :doc-id="props.docId"
      :user-name="props.userName"
      :collab="props.collab"
      @update:model-value="emit('update:modelValue', $event)"
      @change="emit('change', $event)"
      @ready="emit('ready')"
    />
  </MilkdownProvider>
</template>
