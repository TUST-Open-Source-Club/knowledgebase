<script setup lang="ts">
  import { ApiError } from '@infrastructure/http/client';
  import { spaceApi } from '@infrastructure/http/api';
  import type { Space } from '~/types/api';
  definePageMeta({ layout: 'app' });

  useHead({ title: '知识空间' });
  const spaces = ref<Space[]>([]);
  const loading = ref(true);
  const error = ref('');
  const creating = ref(false);
  const form = reactive({ name: '', description: '' });

  async function load() {
    loading.value = true;
    error.value = '';
    try {
      spaces.value = (await spaceApi.list()).items;
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '加载空间失败';
    } finally {
      loading.value = false;
    }
  }

  async function createSpace() {
    if (!form.name.trim()) return;
    creating.value = true;
    error.value = '';
    try {
      const space = await spaceApi.create({
        name: form.name.trim(),
        description: form.description.trim() || undefined,
      });
      form.name = '';
      form.description = '';
      await navigateTo(`/spaces/${space.id}`);
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '创建空间失败';
    } finally {
      creating.value = false;
    }
  }

  onMounted(load);
</script>

<template>
  <section class="app-page">
    <header class="page-head">
      <div>
        <p class="eyebrow">Workspace</p>
        <h1 class="page-title">知识空间</h1>
        <p class="page-sub">每个空间是一组文档、成员与权限的边界。从这里开始整理属于社团的知识。</p>
      </div>
      <div class="head-actions">
        <NuxtLink class="btn btn-secondary" to="/search">全文搜索</NuxtLink>
        <a class="btn btn-primary" href="#new-space">新建空间</a>
      </div>
    </header>

    <p v-if="error" class="alert">{{ error }}</p>

    <div class="workspace-grid">
      <section class="space-grid" :aria-busy="loading">
        <article v-for="(space, index) in spaces" :key="space.id" class="space-card">
          <div class="space-top">
            <span class="space-mark" :class="`tone-${index % 4}`">{{
              space.name.slice(0, 1)
            }}</span>
            <span class="badge" :class="space.my_role === 'OWNER' ? 'badge-green' : 'badge-ink'">
              {{ space.my_role }}
            </span>
          </div>
          <div class="space-body">
            <h2>
              <NuxtLink :to="`/spaces/${space.id}`">{{ space.name }}</NuxtLink>
            </h2>
            <p>{{ space.description || '这个空间还没有描述。' }}</p>
          </div>
          <div class="space-foot">
            <span>{{ space.doc_count }} 篇文档</span>
            <NuxtLink :to="`/spaces/${space.id}`" class="enter">进入空间 <span>→</span></NuxtLink>
          </div>
        </article>

        <div v-if="loading" class="space-card skeleton" aria-hidden="true" />
        <div v-if="!loading && spaces.length === 0" class="empty-state">
          <strong>还没有空间</strong>
          <span>创建第一个空间，把项目经验与共同记忆放进来。</span>
        </div>
      </section>

      <aside id="new-space" class="create-panel panel panel-pad">
        <div class="panel-head">
          <h2>新建空间</h2>
          <span class="badge">P0</span>
        </div>
        <p class="hint">空间创建后，你将成为 OWNER，可以邀请成员并分配角色。</p>
        <form class="create-form" @submit.prevent="createSpace">
          <label class="field">
            <span>空间名称</span>
            <input
              v-model="form.name"
              class="input"
              maxlength="128"
              required
              placeholder="例如：前端组知识库"
            />
          </label>
          <label class="field">
            <span>描述 <em>可选</em></span>
            <textarea
              v-model="form.description"
              class="textarea"
              maxlength="1024"
              rows="3"
              placeholder="这个空间用来沉淀什么？"
            />
          </label>
          <button class="btn btn-primary btn-block" type="submit" :disabled="creating">
            {{ creating ? '创建中…' : '创建空间' }}
          </button>
        </form>
      </aside>
    </div>
  </section>
</template>

<style scoped>
  .head-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.55rem;
  }
  .workspace-grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 21rem;
    gap: 1.4rem;
    align-items: start;
  }
  .space-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(17rem, 1fr));
    gap: 0.9rem;
  }
  .space-card {
    display: flex;
    min-height: 13.5rem;
    flex-direction: column;
    padding: 1.2rem;
    border: 1px solid var(--line);
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: var(--shadow-sm);
    transition:
      transform 0.18s ease,
      box-shadow 0.18s ease,
      border-color 0.18s ease;
  }
  .space-card:hover {
    transform: translateY(-3px);
    border-color: var(--line-strong);
    box-shadow: var(--shadow-md);
  }
  .space-top {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
  }
  .space-mark {
    display: grid;
    width: 42px;
    height: 42px;
    place-items: center;
    border-radius: 12px;
    font-size: 1rem;
    font-weight: 750;
  }
  .tone-0 {
    background: #fff1ec;
    color: #b44a31;
  }
  .tone-1 {
    background: #eef4ff;
    color: #3355a8;
  }
  .tone-2 {
    background: #e9f7f2;
    color: #0f766e;
  }
  .tone-3 {
    background: #f6efff;
    color: #6d4a9a;
  }
  .space-body {
    flex: 1;
    padding-top: 1.25rem;
  }
  .space-body h2 {
    margin: 0;
    font-size: 1.08rem;
    letter-spacing: -0.015em;
  }
  .space-body h2 a {
    color: var(--ink);
    text-decoration: none;
  }
  .space-body p {
    display: -webkit-box;
    margin: 0.45rem 0 0;
    overflow: hidden;
    color: var(--muted-ink);
    font-size: 0.8rem;
    line-height: 1.65;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 3;
  }
  .space-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    padding-top: 1rem;
    color: #a0a4ac;
    font-size: 0.7rem;
  }
  .enter {
    color: var(--accent);
    font-weight: 700;
    text-decoration: none;
  }
  .enter span {
    display: inline-block;
    transition: transform 0.15s ease;
  }
  .enter:hover span {
    transform: translateX(3px);
  }
  .create-panel {
    position: sticky;
    top: 82px;
  }
  .hint {
    margin: 0.7rem 0 1rem;
    color: var(--muted-ink);
    font-size: 0.76rem;
    line-height: 1.65;
  }
  .create-form {
    display: grid;
    gap: 0.8rem;
  }
  .field em {
    color: #b4b7bd;
    font-style: normal;
    font-weight: 400;
  }
  .skeleton {
    background: linear-gradient(100deg, #fff 20%, #faf9f6 45%, #fff 70%);
    background-size: 200% 100%;
    animation: shimmer 1.4s infinite linear;
  }
  @keyframes shimmer {
    to {
      background-position: -200% 0;
    }
  }
  @media (max-width: 980px) {
    .workspace-grid {
      grid-template-columns: 1fr;
    }
    .create-panel {
      position: static;
      order: -1;
    }
  }
</style>
