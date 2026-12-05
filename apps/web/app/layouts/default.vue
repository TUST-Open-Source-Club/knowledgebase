<script setup lang="ts">
  import { computed } from 'vue';
  const site = await useSiteSettings();
  const auth = useAuthStore();
  const route = useRoute();
  useHead(() => ({
    bodyAttrs: { style: undefined },
    link: [{ rel: 'icon', href: site.value.logo_url || '/icon/favicon.svg' }],
  }));
  const isHome = computed(() => route.path === '/');
  const initials = computed(() => (auth.user?.name ?? '知').slice(0, 1).toUpperCase());
</script>

<template>
  <div class="site-shell">
    <header class="site-header">
      <NuxtLink class="site-brand" to="/">
        <img :src="site.logo_url || '/icon/favicon.svg'" alt="" />
        <span>
          <strong>{{ site.site_short_name }}</strong>
          <small>{{ site.site_subtitle }}</small>
        </span>
      </NuxtLink>
      <nav class="site-nav" aria-label="站点导航">
        <NuxtLink v-if="isHome" to="/#features">能力</NuxtLink>
        <NuxtLink v-if="isHome" to="/#about">关于</NuxtLink>
        <NuxtLink to="/search">搜索</NuxtLink>
        <template v-if="auth.isAuthenticated">
          <NuxtLink class="nav-user" to="/spaces">
            <span class="avatar">{{ initials }}</span>
            {{ auth.user?.name }}
          </NuxtLink>
        </template>
        <template v-else>
          <NuxtLink class="nav-login" to="/login">登录</NuxtLink>
          <NuxtLink class="btn btn-primary btn-sm" to="/register">注册</NuxtLink>
        </template>
      </nav>
    </header>

    <main>
      <slot />
    </main>

    <footer class="site-footer">
      <span
        >{{ site.site_name }} ·
        <a :href="site.creator_url" target="_blank" rel="noreferrer">{{
          site.creator_name
        }}</a></span
      >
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
  .site-shell {
    display: flex;
    min-height: 100dvh;
    flex-direction: column;
    background: var(--paper);
  }
  .site-shell main {
    flex: 1;
  }
  .site-header {
    position: sticky;
    z-index: 20;
    top: 0;
    display: flex;
    width: min(1200px, calc(100% - 3rem));
    height: 72px;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    margin: 0 auto;
    border-bottom: 1px solid var(--line);
    background: rgb(246 245 242 / 88%);
    backdrop-filter: blur(14px);
  }
  .site-brand {
    display: inline-flex;
    align-items: center;
    gap: 0.6rem;
    color: var(--ink);
    text-decoration: none;
  }
  .site-brand img {
    width: 32px;
    height: 32px;
    border-radius: 9px;
  }
  .site-brand span {
    display: grid;
    gap: 0.03rem;
  }
  .site-brand strong {
    font-size: 0.95rem;
    letter-spacing: 0.04em;
  }
  .site-brand small {
    color: var(--muted-ink);
    font-size: 0.58rem;
    letter-spacing: 0.12em;
    text-transform: uppercase;
  }
  .site-nav {
    display: flex;
    align-items: center;
    gap: 1.2rem;
    color: var(--ink-soft);
    font-size: 0.8rem;
  }
  .site-nav a {
    color: var(--ink-soft);
    text-decoration: none;
  }
  .site-nav a:hover {
    color: var(--accent);
  }
  .nav-login {
    font-weight: 650;
  }
  .nav-user {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    padding: 0.2rem 0.5rem 0.2rem 0.2rem;
    border-radius: 999px;
    background: #fff;
    box-shadow: var(--shadow-sm);
  }
  .site-footer {
    display: flex;
    flex-wrap: wrap;
    width: min(1200px, calc(100% - 3rem));
    justify-content: space-between;
    gap: 0.5rem;
    padding: 1.4rem 0;
    margin: 0 auto;
    border-top: 1px solid var(--line);
    color: #a3a7af;
    font-size: 0.66rem;
  }
  @media (max-width: 720px) {
    .site-header,
    .site-footer {
      width: calc(100% - 2rem);
    }
    .site-nav > a:not(.nav-login):not(.btn):not(.nav-user) {
      display: none;
    }
  }
</style>
