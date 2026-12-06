<script setup lang="ts">
  import { ApiError } from '@infrastructure/http/client';
  import { groupApi, usersApi } from '@infrastructure/http/api';
  import type { UserBrief, UserGroup, UserGroupDetail } from '~/types/api';

  const groups = ref<UserGroup[]>([]);
  const selected = ref<UserGroupDetail | null>(null);
  const name = ref('');
  const description = ref('');
  const searchTerm = ref('');
  const candidates = ref<UserBrief[]>([]);
  const selectedUsers = ref<UserBrief[]>([]);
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

  function toggleCandidate(user: UserBrief) {
    const index = selectedUsers.value.findIndex((item) => item.id === user.id);
    if (index === -1) selectedUsers.value.push(user);
    else selectedUsers.value.splice(index, 1);
  }

  async function addMembers() {
    if (!selected.value || selectedUsers.value.length === 0) return;
    const groupId = selected.value.group.id;
    try {
      let detail = selected.value;
      for (const user of selectedUsers.value) {
        detail = await groupApi.addMember(groupId, user.id);
      }
      selected.value = detail;
      selectedUsers.value = [];
      candidates.value = [];
      searchTerm.value = '';
      await load();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '添加成员失败';
    }
  }

  async function removeMember(userId: string, userName: string) {
    if (!selected.value) return;
    if (!window.confirm(`从用户组移除「${userName}」？`)) return;
    try {
      selected.value = await groupApi.removeMember(selected.value.group.id, userId);
      await load();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '移除成员失败';
    }
  }

  const page = ref(1);
  const pageSize = 6;
  const pageCount = computed(() => Math.max(1, Math.ceil(groups.value.length / pageSize)));
  const pagedGroups = computed(() =>
    groups.value.slice((page.value - 1) * pageSize, page.value * pageSize)
  );

  function changePage(next: number) {
    page.value = Math.min(Math.max(next, 1), pageCount.value);
  }

  onMounted(load);
</script>

<template>
  <div class="group-admin">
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
            v-for="group in pagedGroups"
            :key="group.id"
            :class="{ active: selected?.group.id === group.id }"
          >
            <button type="button" class="group-select" @click="open(group)">
              <strong>{{ group.name }}</strong>
              <small>{{ group.member_count }} 人 · {{ group.description || '无描述' }}</small>
            </button>
            <button
              type="button"
              class="icon-btn danger"
              title="删除用户组"
              aria-label="删除用户组"
              @click="removeGroup(group)"
            >
              🗑
            </button>
          </li>
        </ul>
        <p v-if="groups.length === 0" class="muted small">还没有全局用户组。</p>
        <div v-if="pageCount > 1" class="group-pager">
          <button type="button" :disabled="page <= 1" @click="changePage(page - 1)">上一页</button>
          <span>{{ page }} / {{ pageCount }}</span>
          <button type="button" :disabled="page >= pageCount" @click="changePage(page + 1)">
            下一页
          </button>
        </div>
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
          <button
            type="button"
            class="btn btn-ghost btn-sm danger-text"
            @click="removeMember(member.user.id, member.user.name)"
          >
            🗑 移出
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
          :class="{ selected: selectedUsers.some((item) => item.id === user.id) }"
          @click="toggleCandidate(user)"
        >
          {{ user.name }} <small>{{ user.id }}</small>
        </button>
      </div>
      <div v-if="selectedUsers.length" class="add-member">
        <span class="selected-list">
          <span v-for="user in selectedUsers" :key="user.id" class="selected-chip">
            {{ user.name }}
            <button type="button" title="取消选择" @click="toggleCandidate(user)">−</button>
          </span>
        </span>
        <button class="btn btn-primary btn-sm" type="button" @click="addMembers">
          加入用户组（{{ selectedUsers.length }}）
        </button>
      </div>
    </section>
  </div>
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
  .danger-text {
    color: #b42318;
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

  .group-admin {
    display: grid;
    gap: 1rem;
  }
  .group-list {
    max-height: 360px;
    overflow-y: auto;
    padding-right: 0.25rem;
    scrollbar-width: thin;
  }
  .group-member-list {
    max-height: 280px;
    overflow-y: auto;
    scrollbar-width: thin;
    padding-right: 0.2rem;
  }
  .group-pager {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    margin-top: 0.7rem;
    color: var(--muted-ink);
    font-size: 0.68rem;
  }
  .group-pager button {
    padding: 0.25rem 0.5rem;
    border: 1px solid #e7e3dc;
    border-radius: 5px;
    background: #fff;
    color: var(--ink-soft);
    font: inherit;
    font-size: 0.66rem;
    cursor: pointer;
  }
  .group-pager button:disabled {
    opacity: 0.4;
    cursor: default;
  }
</style>
