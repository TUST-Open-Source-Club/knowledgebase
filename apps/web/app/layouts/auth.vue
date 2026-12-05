<script setup lang="ts">
  const site = await useSiteSettings();
  useHead(() => ({ link: [{ rel: 'icon', href: site.value.logo_url || '/icon/favicon.svg' }] }));
</script>

<template>
  <div class="auth-shell">
    <aside class="auth-aside">
      <NuxtLink class="auth-brand" to="/">
        <img :src="site.logo_url || '/icon/favicon.svg'" alt="" />
        <span>{{ site.site_short_name }} · {{ site.site_subtitle }}</span>
      </NuxtLink>
      <div class="auth-quote">
        <p class="eyebrow">{{ site.creator_name }}</p>
        <h1>把社团的知识，<br />留在不会消失的地方。</h1>
        <p>{{ site.site_description }}</p>
      </div>
      <ul class="auth-points">
        <li><span>01</span>按空间组织文档与成员权限</li>
        <li><span>02</span>Markdown 编辑与历史版本</li>
        <li><span>03</span>评论、搜索与公开分享</li>
      </ul>
      <p class="auth-org">
        <a :href="site.creator_url" target="_blank" rel="noreferrer">{{ site.creator_name }}</a>
      </p>
    </aside>
    <main class="auth-main">
      <slot />
    </main>
  </div>
</template>

<style scoped>
  .auth-shell {
    display: grid;
    min-height: 100dvh;
    grid-template-columns: minmax(0, 1.08fr) minmax(28rem, 0.92fr);
    background: var(--paper);
  }
  .auth-aside {
    position: relative;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    padding: 2.2rem 3rem;
    overflow: hidden;
    background: #171b25;
    color: #fff;
  }
  .auth-aside::before {
    position: absolute;
    inset: -30% -20% auto 35%;
    height: 36rem;
    background: radial-gradient(circle, rgb(232 111 79 / 42%), transparent 62%);
    content: '';
    filter: blur(10px);
  }
  .auth-aside::after {
    position: absolute;
    right: -8rem;
    bottom: -10rem;
    width: 30rem;
    height: 30rem;
    border: 1px solid rgb(255 255 255 / 12%);
    border-radius: 50%;
    content: '';
  }
  .auth-brand {
    position: relative;
    z-index: 1;
    display: inline-flex;
    align-items: center;
    gap: 0.6rem;
    color: #fff;
    font-size: 0.85rem;
    font-weight: 650;
    letter-spacing: 0.04em;
    text-decoration: none;
  }
  .auth-brand img {
    width: 32px;
    height: 32px;
    border-radius: 9px;
  }
  .auth-quote {
    position: relative;
    z-index: 1;
    max-width: 32rem;
    margin: 4rem 0;
  }
  .auth-quote .eyebrow {
    color: #f0a28d;
  }
  .auth-quote h1 {
    margin: 0;
    font-size: clamp(2.2rem, 4vw, 3.6rem);
    line-height: 1.12;
    letter-spacing: -0.06em;
  }
  .auth-quote p:last-child {
    max-width: 28rem;
    margin: 1.2rem 0 0;
    color: rgb(255 255 255 / 62%);
    font-size: 0.9rem;
    line-height: 1.8;
  }
  .auth-points {
    position: relative;
    z-index: 1;
    display: grid;
    gap: 0.55rem;
    padding: 0;
    margin: 0;
    list-style: none;
    color: rgb(255 255 255 / 72%);
    font-size: 0.8rem;
  }
  .auth-points li {
    display: flex;
    align-items: center;
    gap: 0.8rem;
  }
  .auth-points span {
    color: #f0a28d;
    font-size: 0.65rem;
    font-weight: 750;
    letter-spacing: 0.1em;
  }
  .auth-org {
    position: relative;
    z-index: 1;
    margin: 2.5rem 0 0;
    color: rgb(255 255 255 / 35%);
    font-size: 0.66rem;
    letter-spacing: 0.05em;
  }
  .auth-main {
    display: grid;
    align-items: center;
    padding: 3rem 2rem;
  }
  @media (max-width: 900px) {
    .auth-shell {
      grid-template-columns: 1fr;
    }
    .auth-aside {
      display: none;
    }
    .auth-main {
      min-height: 100dvh;
    }
  }
</style>
