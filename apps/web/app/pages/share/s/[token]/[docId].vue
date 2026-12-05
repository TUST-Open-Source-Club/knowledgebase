<script setup lang="ts">
  import { ApiError } from '@infrastructure/http/client';
  import { shareApi } from '@infrastructure/http/api';
  import type { PublicDocument } from '~/types/api';

  const route = useRoute();
  const token = computed(() => String(route.params.token));
  const docId = computed(() => String(route.params.docId));
  const data = ref<PublicDocument | null>(null);
  const error = ref('');
  const loading = ref(true);

  useHead(() => ({ title: data.value ? `${data.value.document.title} · 分享` : '分享文档' }));

  onMounted(async () => {
    try {
      data.value = await shareApi.spaceDocument(token.value, docId.value);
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
      <NuxtLink class="back" :to="`/share/s/${token}`">← 返回空间</NuxtLink>
      <h1>{{ data.document.title }}</h1>
      <p class="meta">
        最后更新 {{ new Date(data.content.updated_at).toLocaleString() }} · v{{
          data.content.revision
        }}
      </p>
      <article class="content">
        <ClientOnly>
          <MarkdownEditor :model-value="data.content.content" :editable="false" />
        </ClientOnly>
      </article>
    </template>
  </section>
</template>

<style scoped>
  .share-page {
    max-width: 52rem;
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
  .back {
    display: inline-block;
    margin-bottom: 0.8rem;
    color: #6b7280;
    font-size: 0.8rem;
    text-decoration: none;
  }
  h1 {
    margin: 0;
    font-size: clamp(2rem, 4vw, 3rem);
    letter-spacing: -0.05em;
  }
  .meta {
    margin: 0.5rem 0 2rem;
    color: #9ca3af;
    font-size: 0.8rem;
  }
  .content {
    padding: 1.5rem;
    border: 1px solid rgb(23 27 37 / 8%);
    border-radius: 1.2rem;
    background: #fff;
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
