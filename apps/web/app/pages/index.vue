<script setup lang="ts">
  import type { PageResult, PublicSpaceSummary } from '~/types/api';

  const site = await useSiteSettings();
  useHead({ title: '首页' });
  useSeoMeta({
    description: () => site.value.site_description,
    robots: 'index, follow',
    ogType: 'website',
    ogSiteName: () => site.value.site_name,
  });
  const config = useRuntimeConfig();
  const { data: publicSpaces } = await useFetch<PageResult<PublicSpaceSummary>>('/public/spaces', {
    baseURL: config.public.apiBase,
    query: { page: 1, page_size: 12 },
  });
</script>

<template>
  <div class="home">
    <section class="hero">
      <div class="hero-copy">
        <p class="eyebrow">{{ site.creator_name }} · Firmament</p>
        <h1>把知识放在<br /><em>会持续生长</em>的地方。</h1>
        <p class="lead">
          {{ site.site_short_name }}是{{ site.creator_name }}的类语雀知识库：
          空间、文档、历史版本、评论、搜索与实时协作，一个属于社团自己的知识沉淀平台。
        </p>
        <div class="hero-actions">
          <NuxtLink class="btn btn-primary" to="/spaces">进入知识空间 <span>→</span></NuxtLink>
          <a class="btn btn-secondary" href="#public">浏览公开知识库</a>
        </div>
        <div class="hero-meta">
          <span><strong>Markdown</strong>编辑与版本</span>
          <span><strong>Yjs</strong>实时协作</span>
          <span><strong>AGPL-3.0</strong>开放源码</span>
        </div>
      </div>

      <div class="hero-visual" aria-hidden="true">
        <div class="mock-window">
          <div class="mock-bar"><span /><span /><span /></div>
          <div class="mock-body">
            <aside class="mock-side">
              <p>我的空间</p>
              <span class="mock-space active">前端组知识库</span>
              <span class="mock-space">后端架构</span>
              <span class="mock-space">社团运营</span>
              <div class="mock-tree">
                <span>▤ 新人指南</span>
                <span class="indent">▤ 开发环境</span>
                <span class="indent">▤ 提交规范</span>
                <span>▤ 项目总览</span>
              </div>
            </aside>
            <div class="mock-editor">
              <p class="mock-crumb">知识库 / 前端组知识库 / 新人指南</p>
              <h3>新人指南</h3>
              <p class="mock-line w80" />
              <p class="mock-line w95" />
              <p class="mock-line w60" />
              <div class="mock-code">
                <span>pnpm install</span>
                <span>cargo run -p knowledgebase-server</span>
              </div>
              <div class="mock-foot">
                <span class="mock-avatar">孙</span>
                <span class="mock-avatar">郭</span>
                <span class="mock-live">正在协作</span>
              </div>
            </div>
          </div>
        </div>
        <div class="floating-card"><span>v12</span> 已保存 · 2 人协作</div>
      </div>
    </section>

    <section v-if="publicSpaces?.items.length" id="public" class="public-spaces">
      <div class="section-head public-head">
        <div>
          <p class="eyebrow">Explore</p>
          <h2>公开知识库</h2>
          <p class="section-sub">无需登录，直接阅读社团公开沉淀的内容。</p>
        </div>
        <span class="public-count">{{ publicSpaces.total }} 个公开空间</span>
      </div>
      <div class="public-grid">
        <NuxtLink
          v-for="space in publicSpaces.items"
          :key="space.space_id"
          class="public-card"
          :to="`/p/${space.slug || space.token}`"
        >
          <div class="public-card-top">
            <span class="public-mark">{{ space.name.slice(0, 1) }}</span>
            <span class="public-arrow">↗</span>
          </div>
          <h3>{{ space.name }}</h3>
          <p>{{ space.description || '这个空间还没有描述。' }}</p>
          <span class="public-meta"
            >{{ space.doc_count }} 篇文档 ·
            {{ new Date(space.updated_at).toLocaleDateString() }}</span
          >
        </NuxtLink>
      </div>
    </section>

    <section id="features" class="features">
      <div class="section-head">
        <p class="eyebrow">Capabilities</p>
        <h2>从一篇笔记，到一个组织的记忆。</h2>
      </div>
      <div class="feature-grid">
        <article class="feature-card">
          <span class="feature-index">01</span>
          <h3>空间与权限</h3>
          <p>按空间组织文档，用 OWNER / ADMIN / EDITOR / VIEWER 控制读写边界。</p>
        </article>
        <article class="feature-card">
          <span class="feature-index">02</span>
          <h3>Markdown 编辑</h3>
          <p>Milkdown 所见即所得，自动保存，每次保存留下可回滚的版本。</p>
        </article>
        <article class="feature-card">
          <span class="feature-index">03</span>
          <h3>版本与评论</h3>
          <p>查看历史版本、对比差异、回滚内容，并在文档内讨论。</p>
        </article>
        <article class="feature-card">
          <span class="feature-index">04</span>
          <h3>协作与分享</h3>
          <p>Yjs 实时协作、在线状态、树形目录，以及可被搜索引擎索引的公开分享。</p>
        </article>
      </div>
    </section>

    <section id="about" class="about">
      <div>
        <p class="eyebrow">About</p>
        <h2>为社团长期接力而建。</h2>
      </div>
      <div class="about-copy">
        <p>
          项目从 2026 年 6 月立项，由{{ site.creator_name }}的同学们共同维护。
          我们希望它既是一个可用的知识库，也是一个让新同学学会读代码、写测试、发 PR 的工程样板。
        </p>
        <NuxtLink class="text-link" to="/spaces">进入工作台 →</NuxtLink>
      </div>
    </section>

    <section class="cta">
      <div>
        <p class="eyebrow">Start here</p>
        <h2>把下一次讨论，变成一篇文档。</h2>
      </div>
      <NuxtLink class="btn btn-primary" to="/spaces">开始整理知识 <span>→</span></NuxtLink>
    </section>
  </div>
</template>

<style scoped>
  .home {
    width: min(1200px, calc(100% - 3rem));
    margin: 0 auto;
  }
  .hero {
    display: grid;
    grid-template-columns: minmax(0, 1.02fr) minmax(0, 0.98fr);
    gap: 3.5rem;
    align-items: center;
    padding: 3.2rem 0 4rem;
  }
  .hero-copy h1 {
    margin: 0;
    font-size: clamp(2.8rem, 5.8vw, 5rem);
    line-height: 1.04;
    letter-spacing: -0.075em;
  }
  .hero-copy h1 em {
    color: var(--accent);
    font-style: normal;
  }
  .lead {
    max-width: 35rem;
    margin: 1.4rem 0 0;
    color: var(--muted-ink);
    font-size: 1rem;
    line-height: 1.8;
  }
  .hero-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.65rem;
    margin-top: 1.8rem;
  }
  .hero-actions .btn {
    padding: 0.8rem 1.1rem;
  }
  .hero-meta {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem 1.4rem;
    margin-top: 2.4rem;
    color: #a0a4ac;
    font-size: 0.7rem;
  }
  .hero-meta strong {
    margin-right: 0.25rem;
    color: var(--ink-soft);
    font-weight: 750;
  }
  .hero-visual {
    position: relative;
  }
  .mock-window {
    overflow: hidden;
    border: 1px solid var(--line);
    border-radius: 20px;
    background: #fff;
    box-shadow: var(--shadow-md);
    transform: rotate(-1.2deg);
  }
  .mock-bar {
    display: flex;
    gap: 5px;
    padding: 0.7rem 0.9rem;
    border-bottom: 1px solid var(--line);
    background: #fbfaf8;
  }
  .mock-bar span {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: #e5e1d9;
  }
  .mock-bar span:first-child {
    background: #f0a28d;
  }
  .mock-body {
    display: grid;
    grid-template-columns: 9.5rem minmax(0, 1fr);
    min-height: 22rem;
  }
  .mock-side {
    padding: 1rem 0.8rem;
    border-right: 1px solid var(--line);
    background: #fbfaf8;
  }
  .mock-side p {
    margin: 0 0 0.6rem;
    color: #b3b6bd;
    font-size: 0.55rem;
    font-weight: 750;
    letter-spacing: 0.1em;
    text-transform: uppercase;
  }
  .mock-space {
    display: block;
    padding: 0.3rem 0.4rem;
    border-radius: 5px;
    color: #8d9199;
    font-size: 0.62rem;
  }
  .mock-space.active {
    background: #fff;
    box-shadow: var(--shadow-sm);
    color: var(--ink-soft);
  }
  .mock-tree {
    display: grid;
    gap: 0.3rem;
    padding: 0.7rem 0.4rem 0;
    margin-top: 0.7rem;
    border-top: 1px solid var(--line);
    color: #9ea2aa;
    font-size: 0.58rem;
  }
  .mock-tree .indent {
    padding-left: 0.8rem;
  }
  .mock-editor {
    padding: 1.1rem 1.2rem;
  }
  .mock-crumb {
    margin: 0 0 1.4rem;
    color: #b7bac0;
    font-size: 0.55rem;
  }
  .mock-editor h3 {
    margin: 0 0 0.8rem;
    font-size: 1.25rem;
    letter-spacing: -0.04em;
  }
  .mock-line {
    height: 6px;
    margin: 0.45rem 0;
    border-radius: 3px;
    background: #f0eee9;
  }
  .w80 {
    width: 80%;
  }
  .w95 {
    width: 95%;
  }
  .w60 {
    width: 60%;
  }
  .mock-code {
    display: grid;
    gap: 0.2rem;
    padding: 0.7rem 0.8rem;
    margin: 1rem 0;
    border-radius: 8px;
    background: #171b25;
    color: #d8d5ce;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 0.55rem;
  }
  .mock-foot {
    display: flex;
    align-items: center;
    gap: 0.3rem;
    margin-top: 1.4rem;
  }
  .mock-avatar {
    display: grid;
    width: 20px;
    height: 20px;
    place-items: center;
    border: 2px solid #fff;
    border-radius: 50%;
    background: #e86f4f;
    color: #fff;
    font-size: 0.5rem;
    font-weight: 700;
  }
  .mock-avatar:nth-child(2) {
    background: #3355a8;
  }
  .mock-live {
    margin-left: 0.3rem;
    color: #0f766e;
    font-size: 0.55rem;
  }
  .floating-card {
    position: absolute;
    right: 1.2rem;
    bottom: -1rem;
    padding: 0.6rem 0.8rem;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: #fff;
    box-shadow: var(--shadow-md);
    color: var(--muted-ink);
    font-size: 0.62rem;
    transform: rotate(1.5deg);
  }
  .floating-card span {
    margin-right: 0.2rem;
    color: var(--accent);
    font-weight: 750;
  }
  .public-spaces {
    padding: 4.5rem 0;
    border-top: 1px solid var(--line);
  }
  .public-head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: 1rem;
  }
  .section-sub {
    max-width: 32rem;
    margin: 0.6rem 0 0;
    color: var(--muted-ink);
    font-size: 0.88rem;
    line-height: 1.7;
  }
  .public-count {
    color: #a0a4ac;
    font-size: 0.72rem;
  }
  .public-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 0.8rem;
    margin-top: 2rem;
  }
  .public-card {
    display: flex;
    min-height: 12rem;
    flex-direction: column;
    padding: 1.3rem;
    border: 1px solid var(--line);
    border-radius: var(--radius-lg);
    background: var(--surface);
    color: inherit;
    text-decoration: none;
    transition: 0.18s ease;
  }
  .public-card:hover {
    transform: translateY(-3px);
    box-shadow: var(--shadow-md);
  }
  .public-card-top {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
  }
  .public-mark {
    display: grid;
    width: 40px;
    height: 40px;
    place-items: center;
    border-radius: 11px;
    background: var(--accent-soft);
    color: #b44a31;
    font-size: 1rem;
    font-weight: 750;
  }
  .public-arrow {
    color: #c0c2c8;
    font-size: 0.9rem;
  }
  .public-card h3 {
    margin: 1.2rem 0 0.4rem;
    font-size: 1.02rem;
    letter-spacing: -0.02em;
  }
  .public-card p {
    display: -webkit-box;
    flex: 1;
    margin: 0;
    overflow: hidden;
    color: var(--muted-ink);
    font-size: 0.8rem;
    line-height: 1.65;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
  }
  .public-meta {
    margin-top: 1rem;
    color: #a0a4ac;
    font-size: 0.68rem;
  }
  .features {
    padding: 4.5rem 0;
    border-top: 1px solid var(--line);
  }
  .section-head h2,
  .about h2,
  .cta h2 {
    margin: 0;
    font-size: clamp(1.8rem, 3.2vw, 2.6rem);
    letter-spacing: -0.05em;
  }
  .feature-grid {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 0.8rem;
    margin-top: 2rem;
  }
  .feature-card {
    padding: 1.4rem;
    border: 1px solid var(--line);
    border-radius: var(--radius-lg);
    background: var(--surface);
    transition: 0.18s ease;
  }
  .feature-card:hover {
    transform: translateY(-3px);
    box-shadow: var(--shadow-sm);
  }
  .feature-index {
    color: var(--accent);
    font-size: 0.65rem;
    font-weight: 750;
    letter-spacing: 0.12em;
  }
  .feature-card h3 {
    margin: 1.4rem 0 0.45rem;
    font-size: 1rem;
  }
  .feature-card p {
    margin: 0;
    color: var(--muted-ink);
    font-size: 0.8rem;
    line-height: 1.7;
  }
  .about {
    display: grid;
    grid-template-columns: 1fr 1.1fr;
    gap: 3rem;
    padding: 4rem 0;
    border-top: 1px solid var(--line);
  }
  .about-copy p {
    margin: 0;
    color: var(--muted-ink);
    font-size: 0.92rem;
    line-height: 1.9;
  }
  .text-link {
    display: inline-block;
    margin-top: 1rem;
    color: var(--accent);
    font-size: 0.82rem;
    font-weight: 700;
    text-decoration: none;
  }
  .cta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 1.5rem;
    padding: 2.4rem;
    margin-bottom: 4rem;
    border-radius: var(--radius-xl);
    background: #171b25;
    color: #fff;
  }
  .cta h2 {
    color: #fff;
    font-size: clamp(1.5rem, 2.8vw, 2.1rem);
  }
  .cta .eyebrow {
    color: #f0a28d;
  }
  @media (max-width: 1000px) {
    .hero {
      grid-template-columns: 1fr;
      gap: 2.5rem;
      padding-top: 3rem;
    }
    .hero-visual {
      max-width: 40rem;
    }
    .feature-grid {
      grid-template-columns: repeat(2, 1fr);
    }
    .public-grid {
      grid-template-columns: repeat(2, 1fr);
    }
  }
  @media (max-width: 700px) {
    .home {
      width: calc(100% - 2rem);
    }
    .feature-grid,
    .about,
    .public-grid {
      grid-template-columns: 1fr;
    }
    .mock-body {
      grid-template-columns: 7rem minmax(0, 1fr);
    }
    .mock-side {
      padding: 0.7rem 0.5rem;
    }
    .mock-editor {
      padding: 0.9rem;
    }
    .cta {
      padding: 1.6rem;
    }
  }
</style>
