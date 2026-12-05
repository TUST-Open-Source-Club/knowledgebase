<script setup lang="ts">
  import { ApiError } from '@infrastructure/http/client';
  import { shareApi } from '@infrastructure/http/api';
  import type { PublicSpace } from '~/types/api';

  const route = useRoute();
  const token = computed(() => String(route.params.token));
  const data = ref<PublicSpace | null>(null);
  const error = ref('');
  const loading = ref(true);

  useHead(() => ({ title: data.value ? `${data.value.space.name} · 分享` : '分享空间' }));

  onMounted(async () => {
    try {
      data.value = await shareApi.space(token.value);
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '分享链接已失效';
    } finally {
      loading.value = false;
    }
  });
</script>

<template>
  <section class="share-page">
    <p class="share-flag">只读分享 · 开源协会知识库</p>
    <p v-if="loading" class="muted">加载中…</p>
    <p v-else-if="error" class="alert">{{ error }}</p>
    <template v-else-if="data">
      <h1>{{ data.space.name }}</h1>
      <p class="meta">{{ data.space.description || '这个空间还没有描述' }}</p>
      <ul class="docs">
        <li v-for="document in data.documents" :key="document.id">
          <NuxtLink :to="`/share/s/${token}/${document.id}`">
            <strong>{{ document.title }}</strong>
            <span
              >v{{ document.revision }} ·
              {{ new Date(document.updated_at).toLocaleDateString() }}</span
            >
          </NuxtLink>
        </li>
      </ul>
      <p v-if="data.documents.length === 0" class="muted">空间里还没有文档。</p>
    </template>
  </section>
</template>

<style scoped>
  .share-page {
    max-width: 48rem;
    padding: 3rem 1.5rem 5rem;
    margin: 0 auto;
  }
  .share-flag {
    margin: 0 0 0.8rem;
    color: #e86f4f;
    font-size: 0.72rem;
    font-weight: 700;
    letter-spacing: 0.12em;
    text-transform: uppercase;
  }
  h1 {
    margin: 0;
    font-size: clamp(2rem, 4vw, 3rem);
    letter-spacing: -0.05em;
  }
  .meta {
    margin: 0.5rem 0 2rem;
    color: #6b7280;
  }
  .docs {
    display: grid;
    gap: 0.6rem;
    padding: 0;
    margin: 0;
    list-style: none;
  }
  .docs a {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 1rem;
    padding: 1rem 1.1rem;
    border: 1px solid rgb(23 27 37 / 8%);
    border-radius: 0.9rem;
    background: #fff;
    color: inherit;
    text-decoration: none;
  }
  .docs a:hover {
    border-color: #f3c3b5;
  }
  .docs span {
    color: #9ca3af;
    font-size: 0.72rem;
  }
  .muted,
  .alert {
    padding: 1rem;
    border-radius: 0.8rem;
  }
  .muted {
    color: #6b7280;
  }
  .alert {
    background: #fff1ec;
    color: #b43c1f;
  }
</style>
