<script setup lang="ts">
  import { computed, onBeforeUnmount, onMounted } from 'vue';

  interface MenuItem {
    label: string;
    icon?: string;
    danger?: boolean;
    run: () => void;
  }

  const props = defineProps<{
    x: number;
    y: number;
    items: MenuItem[];
  }>();
  const emit = defineEmits<{ close: [] }>();

  const style = computed(() => ({
    left: `${Math.max(8, Math.min(props.x, window.innerWidth - 210))}px`,
    top: `${Math.max(8, Math.min(props.y, window.innerHeight - props.items.length * 38 - 16))}px`,
  }));

  function select(item: MenuItem) {
    item.run();
    emit('close');
  }

  function onPointerDown(event: PointerEvent) {
    const target = event.target as HTMLElement;
    if (!target.closest('.context-menu')) emit('close');
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') emit('close');
  }

  onMounted(() => {
    document.addEventListener('pointerdown', onPointerDown);
    document.addEventListener('keydown', onKeydown);
  });

  onBeforeUnmount(() => {
    document.removeEventListener('pointerdown', onPointerDown);
    document.removeEventListener('keydown', onKeydown);
  });
</script>

<template>
  <Teleport to="body">
    <div class="context-menu" :style="style" @pointerdown.stop>
      <button
        v-for="item in items"
        :key="item.label"
        type="button"
        :class="{ danger: item.danger }"
        @click="select(item)"
      >
        <span v-if="item.icon" class="ctx-icon">{{ item.icon }}</span>
        {{ item.label }}
      </button>
    </div>
  </Teleport>
</template>

<style scoped>
  .context-menu {
    position: fixed;
    z-index: 120;
    display: grid;
    min-width: 190px;
    padding: 0.3rem;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: #fff;
    box-shadow: 0 18px 55px rgb(23 27 37 / 16%);
  }
  button {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    width: 100%;
    padding: 0.48rem 0.55rem;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--ink-soft);
    font: inherit;
    font-size: 0.75rem;
    text-align: left;
    cursor: pointer;
  }
  button:hover {
    background: #faf9f6;
  }
  button.danger {
    color: #b42318;
  }
  .ctx-icon {
    width: 1rem;
    color: #a3a7af;
    font-size: 0.72rem;
    text-align: center;
  }
</style>
