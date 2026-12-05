<script setup lang="ts">
  const site = await useSiteSettings();
  useHead(() => ({ link: [{ rel: 'icon', href: site.value.logo_url || '/icon/favicon.svg' }] }));
</script>

<template>
  <div class="public-shell">
    <header class="public-header">
      <NuxtLink class="public-brand" to="/">
        <img :src="site.logo_url || '/icon/favicon.svg'" alt="" />
        <span>{{ site.site_short_name }} · {{ site.site_subtitle }}</span>
      </NuxtLink>
      <div class="public-actions">
        <span class="public-note">只读分享</span>
        <NuxtLink class="btn btn-secondary btn-sm" to="/login">登录</NuxtLink>
      </div>
    </header>
    <main class="public-main"><slot /></main>
    <footer class="public-footer">
      <a :href="site.creator_url" target="_blank" rel="noreferrer">{{ site.creator_name }}</a>
      <span>
        {{ site.footer_text }}
        <a v-if="site.contact_email" :href="`mailto:${site.contact_email}`">{{
          site.contact_email
        }}</a>
      </span>
    </footer>
  </div>
</template>

<style scoped>
  .public-shell {
    display: flex;
    min-height: 100dvh;
    flex-direction: column;
    background: var(--paper);
  }
  .public-header {
    display: flex;
    height: 64px;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    padding: 0 2rem;
    border-bottom: 1px solid var(--line);
    background: rgb(251 250 248 / 88%);
    backdrop-filter: blur(12px);
  }
  .public-brand {
    display: inline-flex;
    align-items: center;
    gap: 0.55rem;
    color: var(--ink);
    font-size: 0.82rem;
    font-weight: 650;
    text-decoration: none;
  }
  .public-brand img {
    width: 28px;
    height: 28px;
    border-radius: 8px;
  }
  .public-actions {
    display: flex;
    align-items: center;
    gap: 0.7rem;
  }
  .public-note {
    color: var(--muted-ink);
    font-size: 0.7rem;
  }
  .public-main {
    flex: 1;
  }
  .public-footer {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 0.5rem;
    padding: 1.2rem 2rem;
    border-top: 1px solid var(--line);
    color: #a0a4ac;
    font-size: 0.66rem;
  }
  @media (max-width: 640px) {
    .public-header,
    .public-footer {
      padding: 0 1rem;
    }
    .public-note {
      display: none;
    }
  }
</style>
