<script setup lang="ts">
  import type { PublicDocument } from '~/types/api';
  definePageMeta({ layout: 'public', alias: ['/p/:token/:docId'] });

  const route = useRoute();
  const config = useRuntimeConfig();
  const site = await useSiteSettings();
  const token = computed(() => String(route.params.token));
  const docId = computed(() => String(route.params.docId));
  const { data, error } = await useFetch<PublicDocument>(
    () => `/public/spaces/${token.value}/documents/${docId.value}`,
    { baseURL: config.public.apiBase }
  );

  const html = computed(() =>
    data.value
      ? renderMarkdown(stripMatchingTitle(data.value.content.content, data.value.document.title))
      : ''
  );
  const description = computed(() =>
    data.value ? seoDescription(data.value.content.content, data.value.document.title) : ''
  );
  const canonical = useRequestURL().href;

  useSeoMeta({
    title: () => data.value?.document.title ?? '分享文档',
    description: () => description.value,
    robots: () => (data.value ? 'index, follow, max-image-preview:large' : 'noindex, follow'),
    ogTitle: () => data.value?.document.title ?? '分享文档',
    ogDescription: () => description.value,
    ogType: 'article',
    ogSiteName: () => site.value.site_name,
    twitterCard: 'summary',
  });

  useHead(() => ({
    link: [{ rel: 'canonical', href: canonical }],
    script: data.value
      ? [
          {
            type: 'application/ld+json',
            innerHTML: JSON.stringify({
              '@context': 'https://schema.org',
              '@type': 'Article',
              headline: data.value.document.title,
              dateModified: data.value.content.updated_at,
              author: { '@type': 'Person', name: data.value.content.updated_by.name },
              publisher: { '@type': 'Organization', name: site.value.creator_name },
            }),
          },
        ]
      : [],
  }));
</script>

<template>
  <section class="share-page">
    <p class="share-flag">只读分享 · {{ site.site_name }}</p>
    <p v-if="error" class="alert">分享链接不存在或已撤销。</p>
    <template v-else-if="data">
      <NuxtLink class="back" :to="`/p/${token}`">← 返回空间</NuxtLink>
      <h1>{{ data.document.title }}</h1>
      <p class="meta">
        最后更新 {{ new Date(data.content.updated_at).toLocaleString() }} · v{{
          data.content.revision
        }}
        · {{ data.content.updated_by.name }}
      </p>
      <!-- eslint-disable-next-line vue/no-v-html -->
      <article class="markdown-body" v-html="html" />
      <aside class="share-cta">
        <strong>来自公开分享</strong>
        <span>登录「{{ site.site_name }}」，参与编辑、评论与版本管理。</span>
        <NuxtLink class="btn btn-primary btn-sm" to="/login">进入知识库</NuxtLink>
      </aside>
    </template>
    <p v-else class="muted">加载中…</p>
  </section>
</template>

<style scoped>
  .share-page {
    max-width: 50rem;
    padding: 3rem 1.5rem 5rem;
    margin: 0 auto;
  }
  .share-flag {
    margin: 0 0 0.8rem;
    color: var(--accent);
    font-size: 0.68rem;
    font-weight: 750;
    letter-spacing: 0.14em;
    text-transform: uppercase;
  }
  .back {
    display: inline-block;
    margin-bottom: 0.9rem;
    color: var(--muted-ink);
    font-size: 0.76rem;
    text-decoration: none;
  }
  h1 {
    margin: 0;
    font-size: clamp(2rem, 4.6vw, 3.2rem);
    line-height: 1.12;
    letter-spacing: -0.055em;
  }
  .meta {
    margin: 0.7rem 0 2rem;
    color: #9ca0a8;
    font-size: 0.76rem;
  }
  .share-cta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.8rem;
    padding: 1rem 1.1rem;
    margin-top: 2.5rem;
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    background: #fbfaf8;
    color: var(--muted-ink);
    font-size: 0.76rem;
  }
  .share-cta strong {
    color: var(--ink-soft);
  }
  .share-cta span {
    flex: 1;
    min-width: 14rem;
  }
  .alert {
    padding: 1rem;
    border-radius: var(--radius-md);
    background: var(--accent-soft);
    color: #b44a31;
  }
  .muted {
    color: var(--muted-ink);
  }
</style>
