<script setup lang="ts">
  import { ApiError } from '@infrastructure/http/client';
  import { documentApi, spaceApi, usersApi } from '@infrastructure/http/api';
  import type { AuditLog, DocumentMeta, Space, SpaceMember, UserBrief } from '~/types/api';

  useHead({ title: '空间 · 开源协会知识库' });
  const route = useRoute();
  const spaceId = computed(() => String(route.params.id));
  const space = ref<Space | null>(null);
  const documents = ref<DocumentMeta[]>([]);
  const members = ref<SpaceMember[]>([]);
  const trash = ref<DocumentMeta[]>([]);
  const error = ref('');
  const loading = ref(true);
  const newTitle = ref('');
  const creatingDoc = ref(false);
  const nameDraft = ref('');
  const searchTerm = ref('');
  const searchResults = ref<UserBrief[]>([]);
  const selectedUser = ref<UserBrief | null>(null);
  const inviteRole = ref('EDITOR');
  const inviting = ref(false);
  const auditLogs = ref<AuditLog[]>([]);
  const shareUrl = ref('');
  const shareBusy = ref(false);
  const draggedId = ref<string | null>(null);

  interface TreeItem {
    doc: DocumentMeta;
    depth: number;
  }

  const flattenedTree = computed<TreeItem[]>(() => {
    const children = new Map<string, DocumentMeta[]>();
    for (const doc of documents.value) {
      const key = doc.parent_id ?? 'root';
      const list = children.get(key) ?? [];
      list.push(doc);
      children.set(key, list);
    }
    const sortNodes = (nodes: DocumentMeta[]) =>
      nodes.sort((a, b) => a.sort_order - b.sort_order || a.title.localeCompare(b.title));

    const result: TreeItem[] = [];
    const walk = (parent: string, depth: number) => {
      for (const doc of sortNodes(children.get(parent) ?? [])) {
        result.push({ doc, depth });
        walk(doc.id, depth + 1);
      }
    };
    walk('root', 0);
    return result;
  });

  const canManage = computed(
    () => space.value?.my_role === 'OWNER' || space.value?.my_role === 'ADMIN'
  );
  const isOwner = computed(() => space.value?.my_role === 'OWNER');

  async function load() {
    loading.value = true;
    error.value = '';
    try {
      const [spaceResult, docResult, memberResult, trashResult] = await Promise.all([
        spaceApi.get(spaceId.value),
        spaceApi.documents(spaceId.value),
        spaceApi.members(spaceId.value),
        spaceApi.trash(spaceId.value),
      ]);
      space.value = spaceResult;
      nameDraft.value = spaceResult.name;
      documents.value = docResult.items;
      members.value = memberResult.items;
      trash.value = trashResult.items;
      if (spaceResult.my_role === 'OWNER' || spaceResult.my_role === 'ADMIN') {
        try {
          auditLogs.value = (await spaceApi.audit(spaceId.value)).items;
        } catch {
          auditLogs.value = [];
        }
      }
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '加载空间失败';
    } finally {
      loading.value = false;
    }
  }

  async function moveDocument(parentId: string | null) {
    const id = draggedId.value;
    draggedId.value = null;
    if (!id || id === parentId) return;
    try {
      await documentApi.update(id, { parent_id: parentId ?? '' });
      await load();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '移动文档失败';
    }
  }

  async function reorderDocument(doc: DocumentMeta, direction: -1 | 1) {
    const siblings = documents.value
      .filter((item) => item.parent_id === doc.parent_id)
      .sort((a, b) => a.sort_order - b.sort_order);
    const index = siblings.findIndex((item) => item.id === doc.id);
    const swap = siblings[index + direction];
    if (!swap) return;
    try {
      await Promise.all([
        documentApi.update(doc.id, { sort_order: swap.sort_order }),
        documentApi.update(swap.id, { sort_order: doc.sort_order }),
      ]);
      await load();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '排序失败';
    }
  }

  async function shareSpace() {
    shareBusy.value = true;
    try {
      const link = await spaceApi.share(spaceId.value);
      shareUrl.value = `${window.location.origin}/share/s/${link.token}`;
      await navigator.clipboard?.writeText(shareUrl.value).catch(() => undefined);
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '创建分享链接失败';
    } finally {
      shareBusy.value = false;
    }
  }

  async function createDocument() {
    if (!newTitle.value.trim()) return;
    creatingDoc.value = true;
    try {
      const document = await spaceApi.createDocument(spaceId.value, {
        title: newTitle.value.trim(),
      });
      newTitle.value = '';
      await navigateTo(`/documents/${document.id}`);
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '创建文档失败';
    } finally {
      creatingDoc.value = false;
    }
  }

  async function renameSpace() {
    if (!space.value || !nameDraft.value.trim() || nameDraft.value === space.value.name) return;
    try {
      space.value = await spaceApi.update(spaceId.value, { name: nameDraft.value.trim() });
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '重命名失败';
    }
  }

  async function deleteSpace() {
    if (
      !space.value ||
      !window.confirm(`确定删除空间「${space.value.name}」吗？空间内文档会一并删除。`)
    )
      return;
    try {
      await spaceApi.remove(spaceId.value);
      await navigateTo('/spaces');
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '删除空间失败';
    }
  }

  async function searchUsers() {
    if (!searchTerm.value.trim()) return;
    try {
      searchResults.value = await usersApi.search(searchTerm.value.trim());
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '搜索用户失败';
    }
  }

  async function addMember() {
    if (!selectedUser.value) return;
    inviting.value = true;
    try {
      await spaceApi.addMember(spaceId.value, {
        user_id: selectedUser.value.id,
        role: inviteRole.value,
      });
      searchTerm.value = '';
      searchResults.value = [];
      selectedUser.value = null;
      await load();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '添加成员失败';
    } finally {
      inviting.value = false;
    }
  }

  async function changeRole(member: SpaceMember, role: string) {
    if (!canManage.value || member.role === 'OWNER') return;
    try {
      await spaceApi.updateMember(spaceId.value, member.user.id, role);
      await load();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '修改角色失败';
    }
  }

  async function removeMember(member: SpaceMember) {
    if (member.role === 'OWNER' || !window.confirm(`移除成员「${member.user.name}」？`)) return;
    try {
      await spaceApi.removeMember(spaceId.value, member.user.id);
      await load();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '移除成员失败';
    }
  }

  async function restoreDocument(document: DocumentMeta) {
    try {
      await documentApi.restore(document.id);
      await load();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '还原失败';
    }
  }

  onMounted(load);
</script>

<template>
  <section class="page">
    <p class="breadcrumb"><NuxtLink to="/spaces">知识空间</NuxtLink> / {{ space?.name || '…' }}</p>
    <header v-if="space" class="head">
      <div>
        <div class="title-row">
          <input
            v-if="isOwner"
            v-model="nameDraft"
            class="title-input"
            maxlength="128"
            aria-label="空间名称"
            @blur="renameSpace"
          />
          <h1 v-else>{{ space.name }}</h1>
          <span class="role">{{ space.my_role }}</span>
        </div>
        <p class="subtitle">{{ space.description || '还没有描述' }}</p>
      </div>
      <div class="head-actions">
        <button
          v-if="canManage"
          class="secondary"
          type="button"
          :disabled="shareBusy"
          @click="shareSpace"
        >
          {{ shareBusy ? '生成中…' : '分享空间' }}
        </button>
        <button v-if="isOwner" class="danger" type="button" @click="deleteSpace">删除空间</button>
      </div>
    </header>

    <p v-if="error" class="alert">{{ error }}</p>
    <p v-if="shareUrl" class="share-line">
      空间只读链接：<a :href="shareUrl" target="_blank" rel="noreferrer">{{ shareUrl }}</a>
    </p>

    <div class="columns">
      <main class="panel">
        <div class="section-head">
          <h2>文档</h2>
          <span>{{ documents.length }} 篇</span>
        </div>
        <form class="create-doc" @submit.prevent="createDocument">
          <input v-model="newTitle" maxlength="255" placeholder="新文档标题" required />
          <button type="submit" :disabled="creatingDoc">
            {{ creatingDoc ? '创建中…' : '新建文档' }}
          </button>
        </form>
        <div
          class="tree-root"
          :class="{ over: draggedId !== null }"
          @dragover.prevent
          @drop.prevent="moveDocument(null)"
        >
          拖到这里移到根目录
        </div>
        <ul class="doc-list">
          <li
            v-for="item in flattenedTree"
            :key="item.doc.id"
            :style="{ paddingLeft: `${item.depth * 1.2}rem` }"
            draggable="true"
            @dragstart="draggedId = item.doc.id"
            @dragover.prevent
            @drop.stop.prevent="moveDocument(item.doc.id)"
          >
            <NuxtLink :to="`/documents/${item.doc.id}`">
              <span class="doc-title">{{ item.doc.title }}</span>
              <span class="doc-meta"
                >v{{ item.doc.revision }} · {{ item.doc.updated_by.name }}</span
              >
            </NuxtLink>
            <span class="tree-actions">
              <button type="button" title="上移" @click.prevent="reorderDocument(item.doc, -1)">
                ↑
              </button>
              <button type="button" title="下移" @click.prevent="reorderDocument(item.doc, 1)">
                ↓
              </button>
            </span>
          </li>
        </ul>
        <p v-if="!loading && documents.length === 0" class="empty">还没有文档，创建第一篇吧。</p>
        <details v-if="canManage" class="audit">
          <summary>操作审计（最近 {{ auditLogs.length }} 条）</summary>
          <ul>
            <li v-for="log in auditLogs" :key="log.id">
              <span
                ><strong>{{ log.actor.name }}</strong> · {{ log.action }}</span
              >
              <time>{{ new Date(log.created_at).toLocaleString() }}</time>
            </li>
          </ul>
        </details>
        <details v-if="trash.length" class="trash">
          <summary>回收站（{{ trash.length }}）</summary>
          <ul>
            <li v-for="document in trash" :key="document.id">
              <span>{{ document.title }}</span>
              <button type="button" @click="restoreDocument(document)">还原</button>
            </li>
          </ul>
        </details>
      </main>

      <aside class="panel">
        <div class="section-head">
          <h2>成员</h2>
          <span>{{ members.length }} 人</span>
        </div>
        <ul class="member-list">
          <li v-for="member in members" :key="member.user.id">
            <div>
              <strong>{{ member.user.name }}</strong
              ><span class="member-id">#{{ member.user.id }}</span>
            </div>
            <div class="member-actions">
              <select
                v-if="canManage && member.role !== 'OWNER'"
                :value="member.role"
                @change="changeRole(member, ($event.target as HTMLSelectElement).value)"
              >
                <option value="ADMIN">ADMIN</option>
                <option value="EDITOR">EDITOR</option>
                <option value="VIEWER">VIEWER</option>
              </select>
              <span v-else class="role-text">{{ member.role }}</span>
              <button
                v-if="canManage && member.role !== 'OWNER'"
                type="button"
                class="link-danger"
                @click="removeMember(member)"
              >
                移除
              </button>
            </div>
          </li>
        </ul>

        <form v-if="canManage" class="invite" @submit.prevent="addMember">
          <h3>邀请成员</h3>
          <div class="search-row">
            <input
              v-model="searchTerm"
              placeholder="按昵称或邮箱搜索"
              @keyup.enter.prevent="searchUsers"
            />
            <button type="button" @click="searchUsers">搜索</button>
          </div>
          <ul v-if="searchResults.length" class="search-results">
            <li v-for="candidate in searchResults" :key="candidate.id">
              <button type="button" @click="selectedUser = candidate">
                {{ candidate.name }} <span>#{{ candidate.id }}</span>
              </button>
            </li>
          </ul>
          <p v-if="selectedUser" class="selected">已选择：{{ selectedUser.name }}</p>
          <div class="invite-row">
            <select v-model="inviteRole">
              <option value="EDITOR">EDITOR</option>
              <option value="VIEWER">VIEWER</option>
              <option value="ADMIN">ADMIN</option>
            </select>
            <button type="submit" :disabled="!selectedUser || inviting">
              {{ inviting ? '添加中…' : '添加' }}
            </button>
          </div>
        </form>
      </aside>
    </div>
  </section>
</template>

<style scoped>
  .page {
    max-width: 78rem;
    padding: 2.5rem 1.5rem 5rem;
    margin: 0 auto;
  }
  .breadcrumb {
    margin: 0 0 1rem;
    color: #9ca3af;
    font-size: 0.85rem;
  }
  .breadcrumb a {
    color: #6b7280;
    text-decoration: none;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: 1rem;
    margin-bottom: 1.5rem;
  }
  .title-row {
    display: flex;
    align-items: center;
    gap: 0.75rem;
  }
  h1 {
    margin: 0;
    font-size: clamp(2rem, 4vw, 2.8rem);
    letter-spacing: -0.05em;
  }
  .title-input {
    width: min(30rem, 70vw);
    padding: 0.2rem 0.4rem;
    border: 1px solid transparent;
    border-radius: 0.5rem;
    background: transparent;
    color: #171b25;
    font: inherit;
    font-size: clamp(2rem, 4vw, 2.8rem);
    font-weight: 700;
    letter-spacing: -0.05em;
  }
  .title-input:hover,
  .title-input:focus {
    border-color: #e5e7eb;
    background: #fff;
    outline: none;
  }
  .role {
    padding: 0.25rem 0.55rem;
    border-radius: 999px;
    background: #fff1ec;
    color: #b43c1f;
    font-size: 0.72rem;
    font-weight: 700;
  }
  .subtitle {
    margin: 0.5rem 0 0;
    color: #6b7280;
  }
  .danger {
    padding: 0.55rem 0.8rem;
    border: 1px solid #fecaca;
    border-radius: 0.7rem;
    background: #fff;
    color: #b91c1c;
    font: inherit;
    cursor: pointer;
  }
  .alert {
    padding: 0.8rem 1rem;
    border-radius: 0.8rem;
    background: #fff1ec;
    color: #b43c1f;
  }
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 21rem;
    gap: 1.5rem;
  }
  .panel {
    padding: 1.4rem;
    border: 1px solid rgb(23 27 37 / 8%);
    border-radius: 1.2rem;
    background: #fff;
  }
  .section-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 1rem;
  }
  .section-head h2 {
    margin: 0;
    font-size: 1.1rem;
  }
  .section-head span {
    color: #9ca3af;
    font-size: 0.8rem;
  }
  .create-doc {
    display: flex;
    gap: 0.6rem;
    margin-bottom: 1.2rem;
  }
  .create-doc input {
    flex: 1;
    padding: 0.7rem 0.8rem;
    border: 1px solid #e5e7eb;
    border-radius: 0.7rem;
    font: inherit;
    outline: none;
  }
  .create-doc button,
  .invite button {
    padding: 0.7rem 0.9rem;
    border: 0;
    border-radius: 0.7rem;
    background: #171b25;
    color: #fff;
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .create-doc button:disabled,
  .invite button:disabled {
    opacity: 0.5;
  }
  .doc-list {
    display: grid;
    gap: 0.4rem;
    padding: 0;
    margin: 0;
    list-style: none;
  }
  .doc-list a {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.8rem 0.9rem;
    border-radius: 0.7rem;
    color: inherit;
    text-decoration: none;
  }
  .doc-list a:hover {
    background: #f9fafb;
  }
  .doc-title {
    font-weight: 600;
  }
  .doc-meta {
    color: #9ca3af;
    font-size: 0.75rem;
    white-space: nowrap;
  }
  .empty {
    padding: 1.5rem;
    border: 1px dashed #d1d5db;
    border-radius: 0.8rem;
    color: #6b7280;
    text-align: center;
  }
  .trash {
    margin-top: 1.4rem;
    color: #6b7280;
    font-size: 0.85rem;
  }
  .trash ul {
    padding-left: 1rem;
  }
  .trash li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.3rem 0;
  }
  .trash button {
    border: 0;
    background: none;
    color: #e86f4f;
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .member-list {
    display: grid;
    gap: 0.7rem;
    padding: 0;
    margin: 0 0 1.4rem;
    list-style: none;
  }
  .member-list li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.6rem;
  }
  .member-list strong {
    display: block;
    font-size: 0.9rem;
  }
  .member-id {
    color: #9ca3af;
    font-size: 0.7rem;
  }
  .member-actions {
    display: flex;
    align-items: center;
    gap: 0.4rem;
  }
  select {
    padding: 0.35rem 0.4rem;
    border: 1px solid #e5e7eb;
    border-radius: 0.5rem;
    background: #fff;
    font: inherit;
    font-size: 0.75rem;
  }
  .role-text {
    color: #9ca3af;
    font-size: 0.75rem;
  }
  .link-danger {
    border: 0;
    background: none;
    color: #b91c1c;
    font: inherit;
    font-size: 0.75rem;
    cursor: pointer;
  }
  .invite {
    padding-top: 1rem;
    border-top: 1px solid #f3f4f6;
  }
  .invite h3 {
    margin: 0 0 0.7rem;
    font-size: 0.95rem;
  }
  .search-row {
    display: flex;
    gap: 0.4rem;
  }
  .search-row input {
    flex: 1;
    min-width: 0;
    padding: 0.55rem 0.6rem;
    border: 1px solid #e5e7eb;
    border-radius: 0.6rem;
    font: inherit;
  }
  .search-results {
    display: grid;
    gap: 0.3rem;
    padding: 0;
    margin: 0.5rem 0 0;
    list-style: none;
  }
  .search-results button {
    width: 100%;
    padding: 0.5rem 0.6rem;
    border: 1px solid #f3f4f6;
    border-radius: 0.5rem;
    background: #fafafa;
    color: #171b25;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .search-results span {
    color: #9ca3af;
    font-size: 0.7rem;
  }
  .selected {
    margin: 0.5rem 0;
    color: #374151;
    font-size: 0.8rem;
  }
  .invite-row {
    display: flex;
    gap: 0.4rem;
  }
  @media (max-width: 900px) {
    .columns {
      grid-template-columns: 1fr;
    }
  }
</style>
