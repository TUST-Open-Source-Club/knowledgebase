<script setup lang="ts">
  import { ApiError } from '@infrastructure/http/client';
  import { searchApi } from '@infrastructure/http/api';
  import type { SearchHit } from '~/types/api';

  useHead({ title: '搜索 · 开源协会知识库' });
  const q = ref('');
  const results = ref<SearchHit[]>([]);
  const total = ref(0);
  const searched = ref(false);
  const loading = ref(false);
  const error = ref('');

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
  <section class="search-page">
    <p class="breadcrumb"><NuxtLink to="/spaces">知识空间</NuxtLink> / 搜索</p>
    <h1>搜索文档</h1>
    <p class="subtitle">按标题与正文搜索你有权限访问的文档。</p>

    <form class="search-box" @submit.prevent="run">
      <input v-model="q" maxlength="100" placeholder="输入关键词，例如：部署、Milkdown、学期总结" />
      <button type="submit" :disabled="loading">{{ loading ? '搜索中…' : '搜索' }}</button>
    </form>

    <p v-if="error" class="alert">{{ error }}</p>
    <p v-if="searched && !loading" class="result-count">找到 {{ total }} 篇文档</p>

    <ul class="results">
      <li v-for="hit in results" :key="hit.doc_id">
        <NuxtLink :to="`/documents/${hit.doc_id}`">
          <strong>{{ hit.doc_title }}</strong>
          <!-- eslint-disable-next-line vue/no-v-html -->
          <span class="snippet" v-html="hit.snippet" />
          <small>{{ new Date(hit.updated_at).toLocaleString() }}</small>
        </NuxtLink>
      </li>
    </ul>
    <p v-if="searched && results.length === 0" class="empty">没有匹配的文档。</p>
  </section>
</template>

<style scoped>
  .search-page {
    max-width: 54rem;
    padding: 2.5rem 1.5rem 5rem;
    margin: 0 auto;
  }
  .breadcrumb {
    margin: 0 0 1rem;
    color: #9ca3af;
    font-size: 0.85rem;
  }
  .breadcrumb a {
    color: #6b7280;
    text-decoration: none;
  }
  h1 {
    margin: 0;
    font-size: clamp(2rem, 4vw, 2.8rem);
    letter-spacing: -0.05em;
  }
  .subtitle {
    margin: 0.5rem 0 1.5rem;
    color: #6b7280;
  }
  .search-box {
    display: flex;
    gap: 0.6rem;
  }
  .search-box input {
    flex: 1;
    padding: 0.85rem 1rem;
    border: 1px solid #e5e7eb;
    border-radius: 0.8rem;
    font: inherit;
    outline: none;
  }
  .search-box input:focus {
    border-color: #e86f4f;
    box-shadow: 0 0 0 3px rgb(232 111 79 / 12%);
  }
  .search-box button {
    padding: 0.85rem 1.1rem;
    border: 0;
    border-radius: 0.8rem;
    background: #171b25;
    color: #fff;
    font: inherit;
    font-weight: 700;
    cursor: pointer;
  }
  .alert {
    padding: 0.8rem 1rem;
    border-radius: 0.8rem;
    background: #fff1ec;
    color: #b43c1f;
  }
  .result-count {
    color: #6b7280;
    font-size: 0.85rem;
  }
  .results {
    display: grid;
    gap: 0.7rem;
    padding: 0;
    margin: 1rem 0 0;
    list-style: none;
  }
  .results a {
    display: block;
    padding: 1rem 1.1rem;
    border: 1px solid rgb(23 27 37 / 8%);
    border-radius: 0.9rem;
    background: #fff;
    color: inherit;
    text-decoration: none;
  }
  .results a:hover {
    border-color: #f3c3b5;
  }
  .results strong {
    display: block;
    margin-bottom: 0.35rem;
  }
  .snippet {
    display: block;
    color: #4b5563;
    font-size: 0.85rem;
    line-height: 1.7;
  }
  .snippet :deep(mark) {
    padding: 0 0.15rem;
    border-radius: 0.2rem;
    background: #fde68a;
    color: #78350f;
  }
  .results small {
    display: block;
    margin-top: 0.45rem;
    color: #9ca3af;
    font-size: 0.7rem;
  }
  .empty {
    padding: 1.5rem;
    border: 1px dashed #d1d5db;
    border-radius: 0.9rem;
    color: #6b7280;
    text-align: center;
  }
</style>
