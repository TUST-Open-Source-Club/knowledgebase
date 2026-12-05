<script setup lang="ts">
  import { ApiError } from '@infrastructure/http/client';
  import { searchApi } from '@infrastructure/http/api';
  import type { SearchHit } from '~/types/api';
  definePageMeta({ layout: 'app' });

  useHead({ title: '全文搜索' });
  const route = useRoute();
  const q = ref(typeof route.query.q === 'string' ? route.query.q : '');
  const results = ref<SearchHit[]>([]);
  const total = ref(0);
  const searched = ref(false);
  const loading = ref(false);
  const error = ref('');

  onMounted(() => {
    if (q.value.trim()) void run();
  });

  async function run() {
    if (!q.value.trim()) return;
    loading.value = true;
    error.value = '';
    try {
      const result = await searchApi.search(q.value.trim());
      results.value = result.items;
      total.value = result.total;
      searched.value = true;
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '搜索失败';
    } finally {
      loading.value = false;
    }
  }
</script>

<template>
  <section class="app-page search-page">
    <header class="page-head">
      <div>
        <p class="eyebrow">Search</p>
        <h1 class="page-title">全文搜索</h1>
        <p class="page-sub">按标题与正文搜索你有权限访问的文档。</p>
      </div>
    </header>

    <form class="search-box panel" @submit.prevent="run">
      <span class="search-icon">⌕</span>
      <input v-model="q" maxlength="100" placeholder="输入关键词，例如：部署、Milkdown、学期总结" />
      <button class="btn btn-primary" type="submit" :disabled="loading">
        {{ loading ? '搜索中…' : '搜索' }}
      </button>
    </form>

    <p v-if="error" class="alert">{{ error }}</p>
    <p v-if="searched && !loading" class="result-count">
      找到 <strong>{{ total }}</strong> 篇文档
    </p>

    <ul class="results">
      <li v-for="hit in results" :key="hit.doc_id">
        <NuxtLink :to="`/documents/${hit.doc_id}`">
          <span class="result-icon">▤</span>
          <span class="result-body">
            <strong>{{ hit.doc_title }}</strong>
            <!-- eslint-disable-next-line vue/no-v-html -->
            <span class="snippet" v-html="hit.snippet" />
            <small>{{ new Date(hit.updated_at).toLocaleString() }}</small>
          </span>
          <span class="result-arrow">→</span>
        </NuxtLink>
      </li>
    </ul>
    <div v-if="searched && results.length === 0" class="empty-state">
      <strong>没有匹配的文档</strong>
      <span>换个关键词试试，或检查是否有空间访问权限。</span>
    </div>
  </section>
</template>

<style scoped>
  .search-page {
    max-width: 54rem;
  }
  .search-box {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.45rem 0.45rem 0.45rem 0.9rem;
    margin-bottom: 1.2rem;
  }
  .search-icon {
    color: #b0b3ba;
    font-size: 1rem;
  }
  .search-box input {
    min-width: 0;
    flex: 1;
    padding: 0.55rem 0;
    border: 0;
    background: transparent;
    color: var(--ink);
    font: inherit;
    font-size: 0.9rem;
    outline: none;
  }
  .search-box .btn {
    padding: 0.6rem 1rem;
  }
  .result-count {
    color: var(--muted-ink);
    font-size: 0.78rem;
  }
  .result-count strong {
    color: var(--ink);
  }
  .results {
    display: grid;
    gap: 0.5rem;
    padding: 0;
    margin: 0.8rem 0 0;
    list-style: none;
  }
  .results a {
    display: flex;
    align-items: center;
    gap: 0.8rem;
    padding: 1rem 1.05rem;
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    background: var(--surface);
    color: inherit;
    text-decoration: none;
    transition: 0.15s ease;
  }
  .results a:hover {
    transform: translateY(-1px);
    border-color: var(--line-strong);
    box-shadow: var(--shadow-sm);
  }
  .result-icon {
    display: grid;
    width: 34px;
    height: 34px;
    flex: 0 0 34px;
    place-items: center;
    border-radius: 9px;
    background: #f4f2ee;
    color: #9b9fa7;
    font-size: 0.8rem;
  }
  .result-body {
    display: grid;
    min-width: 0;
    flex: 1;
    gap: 0.25rem;
  }
  .result-body strong {
    font-size: 0.88rem;
  }
  .snippet {
    color: var(--muted-ink);
    font-size: 0.78rem;
    line-height: 1.6;
  }
  .snippet :deep(mark) {
    padding: 0 0.15rem;
    border-radius: 3px;
    background: #fde68a;
    color: #78350f;
  }
  .result-body small {
    color: #a8acb4;
    font-size: 0.64rem;
  }
  .result-arrow {
    color: #c0c2c8;
  }
</style>
