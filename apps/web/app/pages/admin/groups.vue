<script setup lang="ts">
  import { ApiError } from '@infrastructure/http/client';
  import { groupApi, usersApi } from '@infrastructure/http/api';
  import type { UserBrief, UserGroup, UserGroupDetail } from '~/types/api';

  definePageMeta({ layout: 'app' });
  useHead({ title: '用户组' });
  const auth = useAuthStore();
  const groups = ref<UserGroup[]>([]);
  const selected = ref<UserGroupDetail | null>(null);
  const name = ref('');
  const description = ref('');
  const searchTerm = ref('');
  const candidates = ref<UserBrief[]>([]);
  const selectedUser = ref<UserBrief | null>(null);
  const error = ref('');
  const message = ref('');
  const busy = ref(false);

  async function load() {
    try {
      groups.value = await groupApi.list();
      if (selected.value) {
        const current = groups.value.find((group) => group.id === selected.value?.group.id);
        selected.value = current ? await groupApi.detail(current.id) : null;
      }
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '加载用户组失败';
    }
  }

  async function open(group: UserGroup) {
    try {
      selected.value = await groupApi.detail(group.id);
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '加载用户组失败';
    }
  }

  async function createGroup() {
    if (!name.value.trim()) return;
    busy.value = true;
    error.value = '';
    message.value = '';
    try {
      await groupApi.create({
        name: name.value.trim(),
        description: description.value.trim() || undefined,
      });
      name.value = '';
      description.value = '';
      message.value = '用户组已创建';
      await load();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '创建用户组失败';
    } finally {
      busy.value = false;
    }
  }

  async function removeGroup(group: UserGroup) {
    if (!window.confirm(`删除用户组「${group.name}」？相关空间授权会一并删除。`)) return;
    try {
      await groupApi.remove(group.id);
      if (selected.value?.group.id === group.id) selected.value = null;
      await load();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '删除用户组失败';
    }
  }

  async function searchUsers() {
    if (!searchTerm.value.trim()) return;
    try {
      candidates.value = await usersApi.search(searchTerm.value.trim());
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '搜索用户失败';
    }
  }

  async function addMember() {
    if (!selected.value || !selectedUser.value) return;
    try {
      selected.value = await groupApi.addMember(selected.value.group.id, selectedUser.value.id);
      selectedUser.value = null;
      candidates.value = [];
      searchTerm.value = '';
      await load();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '添加成员失败';
    }
  }

  async function removeMember(userId: string) {
    if (!selected.value) return;
    try {
      selected.value = await groupApi.removeMember(selected.value.group.id, userId);
      await load();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '移除成员失败';
    }
  }

  onMounted(async () => {
    await auth.init();
    if (!auth.user?.is_site_admin) {
      await navigateTo('/settings');
      return;
    }
    await load();
  });
</script>

<template>
  <section class="app-page">
    <header class="page-head">
      <div>
        <p class="eyebrow">System</p>
        <h1 class="page-title">全局用户组</h1>
        <p class="page-sub">用户组是站点级身份；在空间里给组授予只读 / 读写 / 管理权限。</p>
      </div>
      <NuxtLink class="btn btn-secondary" to="/admin/users">账号管理</NuxtLink>
    </header>

    <p v-if="message" class="note">{{ message }}</p>
    <p v-if="error" class="alert">{{ error }}</p>

    <div class="group-layout">
      <section class="panel panel-pad">
        <div class="panel-head">
          <h2>创建用户组</h2>
          <span class="badge">全局</span>
        </div>
        <form class="group-form" @submit.prevent="createGroup">
          <label class="field"
            ><span>名称</span
            ><input v-model="name" class="input" minlength="2" maxlength="64" required
          /></label>
          <label class="field"
            ><span>描述</span
            ><input v-model="description" class="input" maxlength="255" placeholder="可选"
          /></label>
          <button class="btn btn-primary" type="submit" :disabled="busy">创建用户组</button>
        </form>
      </section>

      <section class="panel panel-pad">
        <div class="panel-head">
          <h2>用户组列表</h2>
          <span class="meta">{{ groups.length }} 个</span>
        </div>
        <ul class="group-list">
          <li
            v-for="group in groups"
            :key="group.id"
            :class="{ active: selected?.group.id === group.id }"
          >
            <button type="button" class="group-select" @click="open(group)">
              <strong>{{ group.name }}</strong>
              <small>{{ group.member_count }} 人 · {{ group.description || '无描述' }}</small>
            </button>
            <button type="button" class="icon-btn danger" title="删除" @click="removeGroup(group)">
              ×
            </button>
          </li>
        </ul>
        <p v-if="groups.length === 0" class="muted small">还没有全局用户组。</p>
      </section>
    </div>

    <section v-if="selected" class="panel panel-pad group-detail">
      <div class="panel-head">
        <div>
          <h2>{{ selected.group.name }}</h2>
          <p class="hint">{{ selected.group.description || '无描述' }}</p>
        </div>
        <span class="badge badge-ink">{{ selected.members.length }} 人</span>
      </div>
      <ul class="group-member-list">
        <li v-for="member in selected.members" :key="member.user.id">
          <span class="avatar">{{ member.user.name.slice(0, 1) }}</span>
          <span
            ><strong>{{ member.user.name }}</strong
            ><small>{{ member.user.id }}</small></span
          >
          <button type="button" class="btn btn-ghost btn-sm" @click="removeMember(member.user.id)">
            移出
          </button>
        </li>
      </ul>
      <form class="member-search" @submit.prevent="searchUsers">
        <input v-model="searchTerm" class="input" placeholder="搜索昵称或邮箱" />
        <button class="btn btn-secondary btn-sm" type="submit">搜索</button>
      </form>
      <div v-if="candidates.length" class="candidate-list">
        <button
          v-for="user in candidates"
          :key="user.id"
          type="button"
          @click="selectedUser = user"
        >
          {{ user.name }} <small>{{ user.id }}</small>
        </button>
      </div>
      <div v-if="selectedUser" class="add-member">
        <span>已选择：{{ selectedUser.name }}</span>
        <button class="btn btn-primary btn-sm" type="button" @click="addMember">加入用户组</button>
      </div>
    </section>
  </section>
</template>

<style scoped>
  .group-layout {
    display: grid;
    grid-template-columns: minmax(0, 0.9fr) minmax(0, 1.1fr);
    gap: 1rem;
    align-items: start;
  }
  .group-form {
    display: grid;
    gap: 0.7rem;
    margin-top: 1rem;
  }
  .group-list {
    display: grid;
    gap: 0.35rem;
    padding: 0;
    margin: 0.8rem 0 0;
    list-style: none;
  }
  .group-list li {
    display: flex;
    align-items: center;
    gap: 0.3rem;
    border: 1px solid #f1eee9;
    border-radius: 8px;
  }
  .group-list li.active {
    border-color: var(--accent);
    background: #fff8f5;
  }
  .group-select {
    display: grid;
    flex: 1;
    gap: 0.15rem;
    padding: 0.55rem 0.6rem;
    border: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .group-select strong {
    color: var(--ink-soft);
    font-size: 0.78rem;
  }
  .group-select small {
    color: var(--muted-ink);
    font-size: 0.66rem;
  }
  .group-detail {
    margin-top: 1rem;
  }
  .hint {
    margin: 0.25rem 0 0;
    color: var(--muted-ink);
    font-size: 0.7rem;
  }
  .group-member-list {
    display: grid;
    gap: 0.4rem;
    padding: 0;
    margin: 0.8rem 0;
    list-style: none;
  }
  .group-member-list li {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.35rem 0;
    border-bottom: 1px solid #f6f3ee;
  }
  .group-member-list li > span:nth-child(2) {
    display: grid;
    gap: 0.1rem;
    flex: 1;
  }
  .group-member-list strong {
    font-size: 0.76rem;
  }
  .group-member-list small {
    color: var(--muted-ink);
    font-size: 0.62rem;
  }
  .member-search {
    display: flex;
    gap: 0.4rem;
    margin-top: 0.7rem;
  }
  .candidate-list {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
    margin-top: 0.5rem;
  }
  .candidate-list button {
    padding: 0.25rem 0.45rem;
    border: 1px solid #e7e3dc;
    border-radius: 5px;
    background: #fff;
    color: var(--ink-soft);
    font: inherit;
    font-size: 0.68rem;
    cursor: pointer;
  }
  .add-member {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    padding: 0.55rem;
    margin-top: 0.6rem;
    border-radius: 7px;
    background: #faf8f4;
    color: var(--muted-ink);
    font-size: 0.72rem;
  }
  @media (max-width: 900px) {
    .group-layout {
      grid-template-columns: 1fr;
    }
  }
</style>
