<script setup lang="ts">
  import { onBeforeUnmount, onMounted, ref, watch } from 'vue';
  import { searchApi } from '@infrastructure/http/api';
  import type { SearchHit } from '~/types/api';

  const router = useRouter();
  const root = ref<HTMLElement | null>(null);
  const input = ref<HTMLInputElement | null>(null);
  const q = ref('');
  const results = ref<SearchHit[]>([]);
  const total = ref(0);
  const open = ref(false);
  const loading = ref(false);
  let timer: ReturnType<typeof setTimeout> | null = null;

  async function run() {
    const keyword = q.value.trim();
    if (!keyword) {
      results.value = [];
      total.value = 0;
      open.value = false;
      return;
    }
    loading.value = true;
    open.value = true;
    try {
      const result = await searchApi.search(keyword, undefined, 1, 6);
      results.value = result.items;
      total.value = result.total;
    } catch {
      results.value = [];
      total.value = 0;
    } finally {
      loading.value = false;
    }
  }

  watch(q, () => {
    if (timer) clearTimeout(timer);
    timer = setTimeout(run, 220);
  });

  function go(hit: SearchHit) {
    q.value = '';
    results.value = [];
    open.value = false;
    router.push(`/documents/${hit.doc_id}`);
  }

  function viewAll() {
    if (!q.value.trim()) return;
    open.value = false;
    router.push(`/search?q=${encodeURIComponent(q.value.trim())}`);
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      open.value = false;
      input.value?.blur();
    }
    if (event.key === 'Enter') {
      if (results.value[0]) go(results.value[0]);
      else viewAll();
    }
  }

  function onPointerDown(event: PointerEvent) {
    if (root.value && !root.value.contains(event.target as Node)) open.value = false;
  }

  onMounted(() => document.addEventListener('pointerdown', onPointerDown));
  onBeforeUnmount(() => {
    document.removeEventListener('pointerdown', onPointerDown);
    if (timer) clearTimeout(timer);
  });
</script>

<template>
  <div ref="root" class="global-search">
    <div class="search-input" :class="{ active: open }">
      <span class="search-glyph">⌕</span>
      <input
        ref="input"
        v-model="q"
        type="search"
        placeholder="搜索文档"
        aria-label="搜索文档"
        @focus="q && (open = true)"
        @keydown="onKeydown"
      />
    </div>

    <div v-if="open && q.trim()" class="search-popover">
      <div v-if="loading" class="search-state">搜索中…</div>
      <template v-else-if="results.length">
        <button
          v-for="hit in results"
          :key="hit.doc_id"
          type="button"
          class="search-hit"
          @click="go(hit)"
        >
          <span class="hit-icon">▤</span>
          <span class="hit-copy">
            <strong>{{ hit.doc_title }}</strong>
            <!-- eslint-disable-next-line vue/no-v-html -->
            <small v-html="hit.snippet" />
          </span>
          <span class="hit-arrow">→</span>
        </button>
        <button type="button" class="view-all" @click="viewAll">查看全部 {{ total }} 个结果</button>
      </template>
      <div v-else class="search-state">没有匹配的文档</div>
    </div>
  </div>
</template>

<style scoped>
  .global-search {
    position: relative;
    width: 250px;
  }
  .search-input {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    padding: 0 0.65rem;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: #fff;
    transition:
      border-color 0.15s ease,
      box-shadow 0.15s ease;
  }
  .search-input.active {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px rgb(232 111 79 / 12%);
  }
  .search-glyph {
    color: #a8acb4;
    font-size: 0.9rem;
  }
  .search-input input {
    width: 100%;
    padding: 0.48rem 0;
    border: 0;
    background: transparent;
    color: var(--ink);
    font: inherit;
    font-size: 0.76rem;
    outline: none;
  }
  .search-input input::-webkit-search-cancel-button {
    display: none;
  }
  .search-popover {
    position: absolute;
    z-index: 50;
    top: calc(100% + 6px);
    right: 0;
    width: 390px;
    padding: 0.45rem;
    border: 1px solid var(--line);
    border-radius: 12px;
    background: #fff;
    box-shadow: 0 20px 60px rgb(23 27 37 / 14%);
  }
  .search-hit {
    display: flex;
    width: 100%;
    align-items: flex-start;
    gap: 0.55rem;
    padding: 0.55rem 0.5rem;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .search-hit:hover {
    background: #faf9f6;
  }
  .hit-icon {
    display: grid;
    width: 26px;
    height: 26px;
    flex: 0 0 26px;
    place-items: center;
    border-radius: 7px;
    background: #f4f2ee;
    color: #9b9fa7;
    font-size: 0.7rem;
  }
  .hit-copy {
    display: grid;
    min-width: 0;
    flex: 1;
    gap: 0.15rem;
  }
  .hit-copy strong {
    overflow: hidden;
    font-size: 0.8rem;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .hit-copy small {
    display: -webkit-box;
    overflow: hidden;
    color: var(--muted-ink);
    font-size: 0.68rem;
    line-height: 1.5;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
  }
  .hit-copy small :deep(mark) {
    padding: 0 0.1rem;
    border-radius: 2px;
    background: #fde68a;
    color: #78350f;
  }
  .hit-arrow {
    color: #c0c2c8;
    font-size: 0.72rem;
  }
  .view-all {
    width: 100%;
    padding: 0.55rem 0.5rem;
    margin-top: 0.25rem;
    border: 0;
    border-top: 1px solid #f3f1ec;
    background: transparent;
    color: var(--accent);
    font: inherit;
    font-size: 0.7rem;
    font-weight: 650;
    text-align: left;
    cursor: pointer;
  }
  .search-state {
    padding: 1rem 0.75rem;
    color: var(--muted-ink);
    font-size: 0.76rem;
    text-align: center;
  }
  @media (max-width: 900px) {
    .global-search {
      width: 180px;
    }
    .search-popover {
      width: 320px;
    }
  }
  @media (max-width: 640px) {
    .global-search {
      width: 100%;
    }
    .search-popover {
      width: min(90vw, 360px);
    }
  }
</style>
