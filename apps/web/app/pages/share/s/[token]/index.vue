<script setup lang="ts">
  import type { PublicSpace } from '~/types/api';
  definePageMeta({ layout: 'public', alias: ['/p/:token'] });

  const route = useRoute();
  const config = useRuntimeConfig();
  const site = await useSiteSettings();
  const token = computed(() => String(route.params.token));
  const { data, error } = await useFetch<PublicSpace>(() => `/public/spaces/${token.value}`, {
    baseURL: config.public.apiBase,
  });
  const canonical = useRequestURL().href;

  useSeoMeta({
    title: () => data.value?.space.name ?? '分享空间',
    description: () => data.value?.space.description || site.value.site_description,
    robots: () => (data.value ? 'index, follow, max-image-preview:large' : 'noindex, follow'),
    ogTitle: () => data.value?.space.name ?? '分享空间',
    ogDescription: () => data.value?.space.description || site.value.site_description,
    ogType: 'website',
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
              '@type': 'CollectionPage',
              name: data.value.space.name,
              description: data.value.space.description,
              hasPart: data.value.documents.map((document) => ({
                '@type': 'Article',
                headline: document.title,
                dateModified: document.updated_at,
              })),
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
      <header class="space-head">
        <span class="space-mark">{{ data.space.name.slice(0, 1) }}</span>
        <div>
          <h1>{{ data.space.name }}</h1>
          <p>{{ data.space.description || '这个空间还没有描述。' }}</p>
        </div>
      </header>
      <ul class="docs">
        <li v-for="document in data.documents" :key="document.id">
          <NuxtLink :to="`/p/${token}/${document.id}`">
            <span class="doc-icon">▤</span>
            <span class="doc-text">
              <strong>{{ document.title }}</strong>
              <small
                >v{{ document.revision }} ·
                {{ new Date(document.updated_at).toLocaleDateString() }}</small
              >
            </span>
            <span class="arrow">→</span>
          </NuxtLink>
        </li>
      </ul>
      <p v-if="data.documents.length === 0" class="empty-state">
        <strong>空间里还没有公开文档</strong>
        <span>等空间成员发布内容后再来看看。</span>
      </p>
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
  .space-head {
    display: flex;
    align-items: flex-start;
    gap: 1rem;
    margin-bottom: 2rem;
  }
  .space-mark {
    display: grid;
    width: 54px;
    height: 54px;
    flex: 0 0 54px;
    place-items: center;
    border-radius: 15px;
    background: var(--accent-soft);
    color: #b44a31;
    font-size: 1.3rem;
    font-weight: 750;
  }
  h1 {
    margin: 0;
    font-size: clamp(2rem, 4.6vw, 3rem);
    line-height: 1.12;
    letter-spacing: -0.055em;
  }
  .space-head p {
    margin: 0.4rem 0 0;
    color: var(--muted-ink);
    font-size: 0.86rem;
    line-height: 1.65;
  }
  .docs {
    display: grid;
    gap: 0.55rem;
    padding: 0;
    margin: 0;
    list-style: none;
  }
  .docs a {
    display: flex;
    align-items: center;
    gap: 0.8rem;
    padding: 1rem 1.1rem;
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    background: var(--surface);
    color: inherit;
    text-decoration: none;
    transition: 0.15s ease;
  }
  .docs a:hover {
    transform: translateY(-1px);
    border-color: var(--line-strong);
    box-shadow: var(--shadow-sm);
  }
  .doc-icon {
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
  .doc-text {
    display: grid;
    min-width: 0;
    flex: 1;
    gap: 0.2rem;
  }
  .doc-text strong {
    overflow: hidden;
    font-size: 0.88rem;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .doc-text small {
    color: #a0a4ac;
    font-size: 0.66rem;
  }
  .arrow {
    color: #c0c2c8;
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
