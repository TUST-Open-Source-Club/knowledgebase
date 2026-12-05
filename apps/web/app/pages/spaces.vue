<script setup lang="ts">
  import { ApiError } from '@infrastructure/http/client';
  import { spaceApi } from '@infrastructure/http/api';
  import type { Space } from '~/types/api';

  useHead({ title: '知识空间 · 开源协会知识库' });
  const auth = useAuthStore();
  const spaces = ref<Space[]>([]);
  const loading = ref(true);
  const error = ref('');
  const creating = ref(false);
  const form = reactive({ name: '', description: '' });

  async function load() {
    loading.value = true;
    error.value = '';
    try {
      const result = await spaceApi.list();
      spaces.value = result.items;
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
      await load();
      await navigateTo(`/spaces/${space.id}`);
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '创建空间失败';
    } finally {
      creating.value = false;
    }
  }

  async function logout() {
    await auth.logout();
    await navigateTo('/login');
  }

  onMounted(load);
</script>

<template>
  <section class="spaces-page">
    <header class="page-head">
      <div>
        <p class="eyebrow">Workspace</p>
        <h1>知识空间</h1>
        <p class="subtitle">每个空间是一组文档与成员权限的边界。</p>
      </div>
      <div class="account">
        <NuxtLink class="nav-link" to="/search">搜索</NuxtLink>
        <NuxtLink class="nav-link" to="/settings">设置</NuxtLink>
        <span v-if="auth.user">{{ auth.user.name }}</span>
        <button class="ghost-button" type="button" @click="logout">退出</button>
      </div>
    </header>

    <p v-if="error" class="alert">{{ error }}</p>

    <div class="layout">
      <section class="space-grid" :aria-busy="loading">
        <article v-for="space in spaces" :key="space.id" class="space-card">
          <div class="space-card-top">
            <span class="role-badge">{{ space.my_role }}</span>
            <span class="doc-count">{{ space.doc_count }} 篇文档</span>
          </div>
          <h2>
            <NuxtLink :to="`/spaces/${space.id}`">{{ space.name }}</NuxtLink>
          </h2>
          <p>{{ space.description || '还没有描述' }}</p>
          <NuxtLink class="card-link" :to="`/spaces/${space.id}`">进入空间 →</NuxtLink>
        </article>

        <p v-if="!loading && spaces.length === 0" class="empty">
          还没有空间。创建第一个空间，开始整理知识。
        </p>
        <p v-if="loading" class="empty">加载中…</p>
      </section>

      <aside class="create-panel">
        <h2>新建空间</h2>
        <form @submit.prevent="createSpace">
          <label>
            <span>名称</span>
            <input v-model="form.name" maxlength="128" required placeholder="例如：前端组知识库" />
          </label>
          <label>
            <span>描述</span>
            <textarea v-model="form.description" maxlength="1024" rows="3" placeholder="可选" />
          </label>
          <button class="primary-button" type="submit" :disabled="creating">
            {{ creating ? '创建中…' : '创建空间' }}
          </button>
        </form>
      </aside>
    </div>
  </section>
</template>

<style scoped>
  .spaces-page {
    max-width: 78rem;
    padding: 3rem 1.5rem 5rem;
    margin: 0 auto;
  }

  .page-head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: 1.5rem;
    margin-bottom: 2rem;
  }

  .eyebrow {
    margin: 0 0 0.4rem;
    color: #e86f4f;
    font-size: 0.75rem;
    font-weight: 700;
    letter-spacing: 0.16em;
    text-transform: uppercase;
  }

  h1 {
    margin: 0;
    font-size: clamp(2rem, 4vw, 3rem);
    letter-spacing: -0.05em;
  }

  .subtitle {
    margin: 0.5rem 0 0;
    color: #6b7280;
  }

  .account {
    display: flex;
    align-items: center;
    gap: 0.8rem;
    color: #374151;
    font-size: 0.9rem;
    font-weight: 600;
  }

  .nav-link {
    color: #6b7280;
    text-decoration: none;
  }

  .nav-link:hover {
    color: #171b25;
  }

  .ghost-button {
    padding: 0.5rem 0.8rem;
    border: 1px solid #e5e7eb;
    border-radius: 0.7rem;
    background: #fff;
    color: #374151;
    font: inherit;
    cursor: pointer;
  }

  .alert {
    padding: 0.8rem 1rem;
    border-radius: 0.8rem;
    background: #fff1ec;
    color: #b43c1f;
  }

  .layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 20rem;
    gap: 1.5rem;
  }

  .space-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(15rem, 1fr));
    gap: 1rem;
    align-content: start;
  }

  .space-card {
    display: flex;
    flex-direction: column;
    min-height: 13rem;
    padding: 1.25rem;
    border: 1px solid rgb(23 27 37 / 8%);
    border-radius: 1.2rem;
    background: #fff;
    box-shadow: 0 12px 30px rgb(23 27 37 / 5%);
  }

  .space-card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 0.75rem;
  }

  .role-badge {
    padding: 0.2rem 0.45rem;
    border-radius: 999px;
    background: #fff1ec;
    color: #b43c1f;
    font-weight: 700;
  }

  .doc-count {
    color: #9ca3af;
  }

  h2 {
    margin: 1rem 0 0.4rem;
    font-size: 1.15rem;
  }

  h2 a {
    color: #171b25;
    text-decoration: none;
  }

  .space-card p {
    flex: 1;
    margin: 0;
    color: #6b7280;
    font-size: 0.9rem;
    line-height: 1.6;
  }

  .card-link {
    margin-top: 1rem;
    color: #e86f4f;
    font-size: 0.85rem;
    font-weight: 700;
    text-decoration: none;
  }

  .empty {
    padding: 2rem;
    border: 1px dashed #d1d5db;
    border-radius: 1rem;
    color: #6b7280;
    text-align: center;
  }

  .create-panel {
    align-self: start;
    padding: 1.4rem;
    border: 1px solid rgb(23 27 37 / 8%);
    border-radius: 1.2rem;
    background: #fff;
  }

  .create-panel h2 {
    margin-top: 0;
    font-size: 1.05rem;
  }

  form {
    display: grid;
    gap: 0.9rem;
  }

  label {
    display: grid;
    gap: 0.35rem;
    color: #374151;
    font-size: 0.82rem;
    font-weight: 600;
  }

  input,
  textarea {
    width: 100%;
    padding: 0.7rem 0.8rem;
    border: 1px solid #e5e7eb;
    border-radius: 0.7rem;
    background: #fff;
    color: #111827;
    font: inherit;
    outline: none;
  }

  input:focus,
  textarea:focus {
    border-color: #e86f4f;
    box-shadow: 0 0 0 3px rgb(232 111 79 / 12%);
  }

  .primary-button {
    padding: 0.75rem 1rem;
    border: 0;
    border-radius: 0.8rem;
    background: #171b25;
    color: #fff;
    font: inherit;
    font-weight: 700;
    cursor: pointer;
  }

  .primary-button:disabled {
    opacity: 0.6;
  }

  @media (max-width: 900px) {
    .layout {
      grid-template-columns: 1fr;
    }
  }
</style>
