<script setup lang="ts">
  import { ApiError } from '@infrastructure/http/client';
  import { documentApi, spaceApi, usersApi } from '@infrastructure/http/api';
  import { fileTitle, fileToMarkdown } from '~/utils/importDocument';
  import JSZip from 'jszip';
  import type {
    AuditLog,
    DocumentMeta,
    GroupPermission,
    Space,
    SpaceGroup,
    SpaceMember,
    UserBrief,
  } from '~/types/api';
  definePageMeta({ layout: 'app' });

  const route = useRoute();
  const { refresh: refreshSpaces } = useSpaceList();
  const spaceId = computed(() => String(route.params.id));
  const space = ref<Space | null>(null);
  useHead(() => ({ title: space.value?.name || '空间' }));
  const documents = ref<DocumentMeta[]>([]);
  const members = ref<SpaceMember[]>([]);
  const trash = ref<DocumentMeta[]>([]);
  const auditLogs = ref<AuditLog[]>([]);
  const error = ref('');
  const loading = ref(true);
  const newTitle = ref('');
  const creatingDoc = ref(false);
  const nameDraft = ref('');
  const searchTerm = ref('');
  const searchResults = ref<UserBrief[]>([]);
  const selectedUser = ref<UserBrief | null>(null);
  const inviteRole = ref<GroupPermission>('WRITE');
  const inviting = ref(false);
  const shareUrl = ref('');
  const contextMenu = ref<{ x: number; y: number } | null>(null);
  const permissionPanel = ref<HTMLDetailsElement | null>(null);
  const membersPanel = ref<HTMLElement | null>(null);
  const shareBusy = ref(false);
  const publicSlug = ref('');
  const publicSaving = ref(false);
  const publicNote = ref('');
  const exporting = ref(false);
  const draggedId = ref<string | null>(null);
  const importing = ref(false);
  const importInput = ref<HTMLInputElement | null>(null);
  const groups = ref<SpaceGroup[]>([]);
  const groupName = ref('');
  const groupPermission = ref<GroupPermission>('READ');
  const groupBusy = ref(false);
  const groupChoices = ref<Record<string, string>>({});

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
      const [spaceResult, docResult, memberResult, trashResult, groupResult] = await Promise.all([
        spaceApi.get(spaceId.value),
        spaceApi.documents(spaceId.value, 1, 100),
        spaceApi.members(spaceId.value, 1, 100),
        spaceApi.trash(spaceId.value, 1, 50),
        spaceApi.groups(spaceId.value),
      ]);
      space.value = spaceResult;
      nameDraft.value = spaceResult.name;
      publicSlug.value = spaceResult.public_slug ?? '';
      documents.value = docResult.items;
      members.value = memberResult.items;
      trash.value = trashResult.items;
      groups.value = groupResult;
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

  function triggerImport() {
    importInput.value?.click();
  }

  async function importFile(event: Event) {
    const input = event.target as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    if (file.size > 20 * 1024 * 1024) {
      error.value = '文件不能超过 20MB';
      return;
    }
    importing.value = true;
    error.value = '';
    try {
      const markdown = await fileToMarkdown(file);
      const doc = await spaceApi.createDocument(spaceId.value, { title: fileTitle(file) });
      await documentApi.putContent(doc.id, markdown, true);
      await load();
      await navigateTo(`/documents/${doc.id}`);
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '导入失败';
    } finally {
      importing.value = false;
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
      await refreshSpaces();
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
      await refreshSpaces();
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
        role: permissionToRole(inviteRole.value),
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

  async function changeRole(member: SpaceMember, permission: string) {
    if (!canManage.value || member.role === 'OWNER') return;
    try {
      await spaceApi.updateMember(spaceId.value, member.user.id, permissionToRole(permission));
      await load();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '修改角色失败';
    }
  }

  function availableMembers(group: SpaceGroup) {
    return members.value.filter(
      (member) => !group.members.some((entry) => entry.user.id === member.user.id)
    );
  }

  async function createGroup() {
    if (!groupName.value.trim()) return;
    groupBusy.value = true;
    try {
      await spaceApi.createGroup(spaceId.value, {
        name: groupName.value.trim(),
        permission: groupPermission.value,
      });
      groupName.value = '';
      await load();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '创建权限组失败';
    } finally {
      groupBusy.value = false;
    }
  }

  async function updateGroupPermission(group: SpaceGroup, permission: GroupPermission) {
    try {
      await spaceApi.updateGroup(spaceId.value, group.id, { permission });
      await load();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '修改权限组失败';
    }
  }

  async function deleteGroup(group: SpaceGroup) {
    if (!window.confirm(`删除权限组「${group.name}」？`)) return;
    try {
      await spaceApi.deleteGroup(spaceId.value, group.id);
      await load();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '删除权限组失败';
    }
  }

  async function addGroupMember(group: SpaceGroup) {
    const userId = groupChoices.value[group.id];
    if (!userId) return;
    try {
      await spaceApi.addGroupMember(spaceId.value, group.id, userId);
      groupChoices.value[group.id] = '';
      await load();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '添加组成员失败';
    }
  }

  async function removeGroupMember(group: SpaceGroup, userId: string) {
    try {
      await spaceApi.removeGroupMember(spaceId.value, group.id, userId);
      await load();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '移除组成员失败';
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

  function openSpaceMenu(event: MouseEvent) {
    event.preventDefault();
    contextMenu.value = { x: event.clientX, y: event.clientY };
  }

  async function exportSpace() {
    if (!space.value) return;
    exporting.value = true;
    try {
      const result = await spaceApi.documents(spaceId.value, 1, 200);
      const zip = new JSZip();
      zip.file(
        'README.md',
        `# ${space.value.name}\n\n${space.value.description}\n\n共 ${result.items.length} 篇文档。\n`
      );
      const used = new Set<string>();
      for (const doc of result.items) {
        const detail = await documentApi.content(doc.id);
        const base = doc.title.replace(/[\\/:*?"<>|]/g, '_').trim() || '未命名文档';
        let filename = `${base}.md`;
        if (used.has(filename)) filename = `${base}-${doc.id}.md`;
        used.add(filename);
        zip.file(`docs/${filename}`, detail.content);
      }
      const blob = await zip.generateAsync({ type: 'blob' });
      const url = URL.createObjectURL(blob);
      const link = document.createElement('a');
      link.href = url;
      link.download = `${space.value.name.replace(/[\\/:*?"<>|]/g, '_')}.zip`;
      link.click();
      URL.revokeObjectURL(url);
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '导出知识库失败';
    } finally {
      exporting.value = false;
    }
  }

  function scrollToMembers() {
    membersPanel.value?.scrollIntoView({ behavior: 'smooth', block: 'start' });
  }

  const spaceMenuItems = computed(() => [
    ...(isOwner.value ? [{ label: '重命名知识库', icon: '✎', run: renameSpace }] : []),
    { label: '导出为 ZIP', icon: '⇩', run: exportSpace },
    { label: '分享知识库', icon: '↗', run: shareSpace },
    ...(isOwner.value ? [{ label: '删除知识库', icon: '×', danger: true, run: deleteSpace }] : []),
  ]);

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

  const publicUrl = computed(() =>
    space.value?.public_slug ? `${window.location.origin}/p/${space.value.public_slug}` : ''
  );

  async function savePublic() {
    publicSaving.value = true;
    publicNote.value = '';
    try {
      const result = await spaceApi.setPublic(spaceId.value, {
        public: true,
        slug: publicSlug.value.trim() || undefined,
      });
      if (space.value) {
        space.value.is_public = result.is_public;
        space.value.public_slug = result.slug;
      }
      publicSlug.value = result.slug ?? '';
      publicNote.value = '已开启公开访问，任何人不登录即可通过链接阅读。';
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '设置公开访问失败';
    } finally {
      publicSaving.value = false;
    }
  }

  async function disablePublic() {
    if (!window.confirm('关闭后公开链接会立即失效，确定关闭？')) return;
    publicSaving.value = true;
    publicNote.value = '';
    try {
      const result = await spaceApi.setPublic(spaceId.value, { public: false });
      if (space.value) {
        space.value.is_public = result.is_public;
        space.value.public_slug = null;
      }
      publicSlug.value = '';
      publicNote.value = '已关闭公开访问。';
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '关闭公开访问失败';
    } finally {
      publicSaving.value = false;
    }
  }

  async function copyPublicUrl() {
    if (!publicUrl.value) return;
    try {
      await navigator.clipboard.writeText(publicUrl.value);
      publicNote.value = '公开链接已复制。';
    } catch {
      publicNote.value = publicUrl.value;
    }
  }

  onMounted(load);
</script>

<template>
  <section class="app-page">
    <p v-if="error" class="alert">{{ error }}</p>

    <header v-if="space" class="space-head" @contextmenu.prevent="openSpaceMenu">
      <div class="space-title-block">
        <div class="space-mark">{{ space.name.slice(0, 1) }}</div>
        <div class="space-title-text">
          <div class="title-row">
            <input
              v-if="isOwner"
              v-model="nameDraft"
              class="title-input"
              maxlength="128"
              aria-label="空间名称"
              @blur="renameSpace"
              @keyup.enter="renameSpace"
            />
            <h1 v-else>{{ space.name }}</h1>
            <span class="badge" :class="space.my_role === 'OWNER' ? 'badge-green' : 'badge-ink'">
              {{ space.my_role }}
            </span>
          </div>
          <p>{{ space.description || '这个空间还没有描述。' }}</p>
        </div>
      </div>
      <div class="space-actions">
        <button
          class="btn btn-secondary import-button"
          type="button"
          :disabled="importing"
          title="支持 Markdown（.md / .markdown）与 Word（.docx）"
          @click="triggerImport"
        >
          <span class="import-icon">⇧</span>
          {{ importing ? '导入中…' : '导入' }}
        </button>
        <input
          ref="importInput"
          class="hidden-import"
          type="file"
          accept=".md,.markdown,.docx"
          hidden
          @change="importFile"
        />
        <a class="btn btn-secondary" href="#public">公开访问</a>
        <a class="btn btn-secondary" href="#permissions">权限设置</a>
        <button
          v-if="canManage"
          class="btn btn-secondary"
          type="button"
          :disabled="shareBusy"
          @click="shareSpace"
        >
          {{ shareBusy ? '生成中…' : '分享空间' }}
        </button>
        <button v-if="isOwner" class="btn btn-danger" type="button" @click="deleteSpace">
          删除空间
        </button>
      </div>
    </header>

    <p v-if="shareUrl" class="note">
      空间只读链接：<a :href="shareUrl" target="_blank" rel="noreferrer">{{ shareUrl }}</a>
    </p>

    <div v-if="space" class="stats">
      <span
        ><strong>{{ documents.length }}</strong> 篇文档</span
      >
      <span
        ><strong>{{ members.length }}</strong> 位成员</span
      >
      <span
        ><strong>{{ trash.length }}</strong> 篇在回收站</span
      >
      <span v-if="canManage"
        ><strong>{{ auditLogs.length }}</strong> 条审计记录</span
      >
    </div>

    <div class="content-grid">
      <main class="panel tree-panel">
        <div class="panel-head tree-head">
          <div>
            <p class="eyebrow">Documents</p>
            <h2>文档树</h2>
          </div>
          <span class="meta">拖动改变层级，↑ / ↓ 调整顺序</span>
        </div>

        <form class="create-doc" @submit.prevent="createDocument">
          <input
            v-model="newTitle"
            class="input"
            maxlength="255"
            placeholder="输入标题，创建一篇新文档"
            required
          />
          <button class="btn btn-primary" type="submit" :disabled="creatingDoc">
            {{ creatingDoc ? '创建中…' : '新建文档' }}
          </button>
        </form>

        <div
          class="root-drop"
          :class="{ over: draggedId !== null }"
          @dragover.prevent
          @drop.prevent="moveDocument(null)"
        >
          松开鼠标移到根目录
        </div>

        <ul class="tree-list">
          <li
            v-for="item in flattenedTree"
            :key="item.doc.id"
            class="tree-item"
            :style="{ paddingLeft: `${item.depth * 1.15}rem` }"
            draggable="true"
            @dragstart="draggedId = item.doc.id"
            @dragover.prevent
            @drop.stop.prevent="moveDocument(item.doc.id)"
          >
            <span class="drag-handle" aria-hidden="true">⠿</span>
            <NuxtLink class="tree-link" :to="`/documents/${item.doc.id}`">
              <span class="doc-bullet" />
              <span class="doc-name">{{ item.doc.title }}</span>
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
        <p v-if="!loading && documents.length === 0" class="empty-state">
          <strong>还没有文档</strong>
          <span>从上方输入标题，创建第一篇文档。</span>
        </p>
      </main>

      <aside class="side-stack">
        <section class="panel panel-pad">
          <div class="panel-head">
            <h2>成员与权限</h2>
            <span class="meta">{{ members.length }} 人</span>
          </div>
          <ul class="member-list">
            <li v-for="member in members" :key="member.user.id">
              <span class="avatar">{{ member.user.name.slice(0, 1) }}</span>
              <span class="member-text">
                <strong>{{ member.user.name }}</strong>
                <small>#{{ member.user.id }}</small>
              </span>
              <select
                v-if="canManage && member.role !== 'OWNER'"
                class="role-select"
                :value="roleToPermission(member.role)"
                @change="changeRole(member, ($event.target as HTMLSelectElement).value)"
              >
                <option
                  v-for="option in permissionOptions"
                  :key="option.value"
                  :value="option.value"
                >
                  {{ option.label }}
                </option>
              </select>
              <span v-else class="badge badge-ink">{{ roleLabel(member.role) }}</span>
              <button
                v-if="canManage && member.role !== 'OWNER'"
                class="icon-btn danger"
                type="button"
                title="移除成员"
                @click="removeMember(member)"
              >
                ×
              </button>
            </li>
          </ul>

          <form v-if="canManage" class="invite" @submit.prevent="addMember">
            <div class="invite-search">
              <input
                v-model="searchTerm"
                class="input"
                placeholder="搜索昵称或邮箱"
                @keyup.enter.prevent="searchUsers"
              />
              <button class="btn btn-secondary btn-sm" type="button" @click="searchUsers">
                搜索
              </button>
            </div>
            <ul v-if="searchResults.length" class="search-results">
              <li v-for="candidate in searchResults" :key="candidate.id">
                <button type="button" @click="selectedUser = candidate">
                  <span class="avatar">{{ candidate.name.slice(0, 1) }}</span>
                  {{ candidate.name }}
                  <small>#{{ candidate.id }}</small>
                </button>
              </li>
            </ul>
            <p v-if="selectedUser" class="selected">已选择：{{ selectedUser.name }}</p>
            <div class="invite-row">
              <select v-model="inviteRole" class="select">
                <option
                  v-for="option in permissionOptions"
                  :key="option.value"
                  :value="option.value"
                >
                  {{ option.label }}
                </option>
              </select>
              <button class="btn btn-primary" type="submit" :disabled="!selectedUser || inviting">
                {{ inviting ? '添加中…' : '添加成员' }}
              </button>
            </div>
          </form>
        </section>

        <details class="panel disclosure group-panel" open>
          <summary>
            <span>权限组</span>
            <span class="summary-note">{{ groups.length }} 个</span>
          </summary>
          <div class="panel-body">
            <p class="panel-intro">
              把成员加入权限组，按组授予「只读 / 读写 / 管理」。最终权限取直接角色与组权限的较高者。
            </p>
            <div v-for="group in groups" :key="group.id" class="group-card">
              <div class="group-head">
                <strong>{{ group.name }}</strong>
                <select
                  v-if="canManage"
                  class="group-permission-select"
                  :value="group.permission"
                  @change="
                    updateGroupPermission(
                      group,
                      ($event.target as HTMLSelectElement).value as GroupPermission
                    )
                  "
                >
                  <option
                    v-for="option in permissionOptions"
                    :key="option.value"
                    :value="option.value"
                  >
                    {{ option.label }}
                  </option>
                </select>
                <span v-else class="badge badge-ink">{{ permissionLabel(group.permission) }}</span>
                <button
                  v-if="canManage"
                  class="icon-btn danger"
                  type="button"
                  title="删除权限组"
                  @click="deleteGroup(group)"
                >
                  ×
                </button>
              </div>
              <div class="group-members">
                <span v-for="entry in group.members" :key="entry.user.id" class="group-member">
                  {{ entry.user.name }}
                  <button
                    v-if="canManage"
                    type="button"
                    title="移出权限组"
                    @click="removeGroupMember(group, entry.user.id)"
                  >
                    ×
                  </button>
                </span>
                <span v-if="group.members.length === 0" class="group-empty">暂无成员</span>
              </div>
              <form v-if="canManage" class="group-add" @submit.prevent="addGroupMember(group)">
                <select v-model="groupChoices[group.id]" class="select">
                  <option value="">选择空间成员</option>
                  <option
                    v-for="member in availableMembers(group)"
                    :key="member.user.id"
                    :value="member.user.id"
                  >
                    {{ member.user.name }}
                  </option>
                </select>
                <button
                  class="btn btn-secondary btn-sm"
                  type="submit"
                  :disabled="!groupChoices[group.id]"
                >
                  加入
                </button>
              </form>
            </div>
            <p v-if="groups.length === 0" class="muted small">还没有权限组。</p>
            <form v-if="canManage" class="group-create" @submit.prevent="createGroup">
              <input v-model="groupName" class="input" maxlength="64" placeholder="新权限组名称" />
              <select v-model="groupPermission" class="select">
                <option
                  v-for="option in permissionOptions"
                  :key="option.value"
                  :value="option.value"
                >
                  {{ option.label }}
                </option>
              </select>
              <button
                class="btn btn-primary btn-sm"
                type="submit"
                :disabled="groupBusy || !groupName.trim()"
              >
                新建
              </button>
            </form>
          </div>
        </details>

        <details v-if="space" id="public" class="panel disclosure public-panel" open>
          <summary>
            <span>公开知识库</span>
            <span class="status-pill" :class="space.is_public ? 'online' : 'offline'">
              {{ space.is_public ? '已公开' : '未公开' }}
            </span>
          </summary>
          <div class="panel-body">
            <p class="panel-intro">
              开启后，任何人不登录即可通过公开链接阅读。地址使用可读 slug，关闭后立即失效。
            </p>
            <template v-if="isOwner">
              <div v-if="space.is_public && publicUrl" class="public-url-card">
                <span class="url-label">公开链接</span>
                <div class="url-line">
                  <code>{{ publicUrl }}</code>
                  <button class="copy-button" type="button" @click="copyPublicUrl">
                    {{ publicNote === '公开链接已复制。' ? '已复制' : '复制' }}
                  </button>
                </div>
              </div>
              <p v-if="publicNote && publicNote !== '公开链接已复制。'" class="public-note">
                {{ publicNote }}
              </p>
              <label class="field public-slug-field">
                <span>公开地址</span>
                <input
                  v-model="publicSlug"
                  class="input"
                  maxlength="64"
                  placeholder="例如 frontend-handbook"
                />
              </label>
              <div class="public-actions">
                <button
                  class="btn btn-primary btn-sm"
                  type="button"
                  :disabled="publicSaving"
                  @click="savePublic"
                >
                  {{ publicSaving ? '保存中…' : space.is_public ? '保存地址' : '设为公开' }}
                </button>
                <button
                  v-if="space.is_public"
                  class="btn btn-ghost btn-sm danger-text"
                  type="button"
                  :disabled="publicSaving"
                  @click="disablePublic"
                >
                  关闭公开
                </button>
              </div>
            </template>
            <p v-else class="panel-intro">只有空间拥有者可以设置公开访问。</p>
          </div>
        </details>

        <details id="permissions" ref="permissionPanel" class="panel disclosure permission-panel">
          <summary>权限设置 <span class="summary-note">空间 / 页面</span></summary>
          <div class="panel-body">
            <p class="permission-hint">
              空间角色决定空间内所有文档页面的读写权限；文档页面继承空间角色，不单独设权限。
            </p>
            <div class="role-list">
              <div class="role-row">
                <span class="role-chip owner">OWNER</span>
                <div><strong>拥有者</strong><small>管理成员、修改空间、删除空间</small></div>
              </div>
              <div class="role-row">
                <span class="role-chip admin">MANAGE</span>
                <div><strong>管理员</strong><small>管理成员、编辑全部文档</small></div>
              </div>
              <div class="role-row">
                <span class="role-chip editor">WRITE</span>
                <div><strong>编辑者</strong><small>创建、编辑和删除文档</small></div>
              </div>
              <div class="role-row">
                <span class="role-chip viewer">READ</span>
                <div><strong>只读者</strong><small>只能查看空间内文档</small></div>
              </div>
            </div>
            <button class="permission-link-button" type="button" @click="scrollToMembers">
              管理成员 →
            </button>
            <p class="permission-hint compact">公开分享链接是只读能力链接，撤销后立即失效。</p>
          </div>
        </details>

        <details v-if="canManage" class="panel panel-pad disclosure">
          <summary>
            操作审计 <span>{{ auditLogs.length }}</span>
          </summary>
          <ul class="audit-list">
            <li v-for="log in auditLogs" :key="log.id">
              <span
                ><strong>{{ log.actor.name }}</strong> · {{ log.action }}</span
              >
              <time>{{ new Date(log.created_at).toLocaleString() }}</time>
            </li>
          </ul>
          <p v-if="auditLogs.length === 0" class="muted small">还没有审计记录。</p>
        </details>

        <details v-if="trash.length" class="panel panel-pad disclosure">
          <summary>
            回收站 <span>{{ trash.length }}</span>
          </summary>
          <ul class="trash-list">
            <li v-for="document in trash" :key="document.id">
              <span>{{ document.title }}</span>
              <button class="btn btn-ghost btn-sm" type="button" @click="restoreDocument(document)">
                还原
              </button>
            </li>
          </ul>
        </details>
      </aside>
    </div>
    <ContextMenu
      v-if="contextMenu"
      :x="contextMenu.x"
      :y="contextMenu.y"
      :items="spaceMenuItems"
      @close="contextMenu = null"
    />
  </section>
</template>

<style scoped>
  .space-head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: 1.2rem;
    margin-bottom: 1rem;
  }
  .space-title-block {
    display: flex;
    align-items: flex-start;
    gap: 1rem;
  }
  .space-mark {
    display: grid;
    width: 52px;
    height: 52px;
    flex: 0 0 52px;
    place-items: center;
    border-radius: 15px;
    background: var(--accent-soft);
    color: #b44a31;
    font-size: 1.3rem;
    font-weight: 750;
  }
  .space-title-text {
    display: grid;
    gap: 0.4rem;
  }
  .title-row {
    display: flex;
    align-items: center;
    gap: 0.65rem;
  }
  .title-row h1 {
    margin: 0;
    font-size: clamp(1.8rem, 3.2vw, 2.5rem);
    letter-spacing: -0.05em;
  }
  .title-input {
    width: min(30rem, 65vw);
    padding: 0.1rem 0.3rem;
    border: 1px solid transparent;
    border-radius: 7px;
    background: transparent;
    color: var(--ink);
    font: inherit;
    font-size: clamp(1.8rem, 3.2vw, 2.5rem);
    font-weight: 700;
    letter-spacing: -0.05em;
    outline: none;
  }
  .title-input:hover,
  .title-input:focus {
    border-color: var(--line);
    background: #fff;
  }
  .space-title-text p {
    margin: 0;
    color: var(--muted-ink);
    font-size: 0.86rem;
    line-height: 1.6;
  }
  .space-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .note a {
    color: inherit;
  }
  .stats {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1.2rem;
    padding: 0.7rem 1rem;
    margin: 1rem 0 1.3rem;
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    background: rgb(255 255 255 / 55%);
    color: var(--muted-ink);
    font-size: 0.75rem;
  }
  .stats strong {
    color: var(--ink);
    font-size: 0.9rem;
  }
  .content-grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 22rem;
    gap: 1.2rem;
    align-items: start;
  }
  .tree-panel {
    padding: 1.3rem;
  }
  .tree-head {
    margin-bottom: 1rem;
  }
  .tree-head h2 {
    font-size: 1.05rem;
  }
  .create-doc {
    display: flex;
    gap: 0.5rem;
    margin-bottom: 0.8rem;
  }
  .create-doc .input {
    flex: 1;
  }
  .root-drop {
    padding: 0.5rem;
    margin-bottom: 0.45rem;
    border: 1px dashed var(--line-strong);
    border-radius: 8px;
    color: #a8acb4;
    font-size: 0.66rem;
    text-align: center;
    transition: 0.15s ease;
  }
  .root-drop.over {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: #b44a31;
  }
  .tree-list {
    display: grid;
    gap: 0.15rem;
    padding: 0;
    margin: 0;
    list-style: none;
  }
  .tree-item {
    display: flex;
    align-items: center;
    gap: 0.3rem;
    min-height: 2.8rem;
    border-radius: 9px;
    transition: background 0.15s ease;
  }
  .tree-item:hover {
    background: #faf9f6;
  }
  .drag-handle {
    color: #c7c9cf;
    font-size: 0.75rem;
    cursor: grab;
  }
  .tree-link {
    display: flex;
    min-width: 0;
    flex: 1;
    align-items: center;
    gap: 0.55rem;
    padding: 0.55rem 0.3rem;
    color: var(--ink-soft);
    text-decoration: none;
  }
  .doc-bullet {
    width: 6px;
    height: 6px;
    flex: 0 0 6px;
    border-radius: 2px;
    background: #d8d4cc;
  }
  .tree-item:hover .doc-bullet {
    background: var(--accent);
  }
  .doc-name {
    overflow: hidden;
    flex: 1;
    font-size: 0.84rem;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .doc-meta {
    color: #b0b3ba;
    font-size: 0.64rem;
    white-space: nowrap;
  }
  .tree-actions {
    display: flex;
    gap: 0.1rem;
    opacity: 0;
    transition: opacity 0.15s ease;
  }
  .tree-item:hover .tree-actions {
    opacity: 1;
  }
  .tree-actions button {
    width: 1.5rem;
    height: 1.5rem;
    border: 1px solid var(--line);
    border-radius: 5px;
    background: #fff;
    color: var(--muted-ink);
    font-size: 0.65rem;
    cursor: pointer;
  }
  .tree-actions button:hover {
    border-color: var(--accent);
    color: var(--accent);
  }
  .side-stack {
    display: grid;
    gap: 0.8rem;
  }
  .member-list {
    display: grid;
    gap: 0.65rem;
    padding: 0;
    margin: 0.9rem 0 0;
    list-style: none;
  }
  .member-list li {
    display: flex;
    align-items: center;
    gap: 0.55rem;
  }
  .member-text {
    display: grid;
    min-width: 0;
    flex: 1;
    gap: 0.05rem;
  }
  .member-text strong {
    overflow: hidden;
    font-size: 0.8rem;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .member-text small {
    color: #a8acb4;
    font-size: 0.6rem;
  }
  .role-select {
    padding: 0.25rem 0.3rem;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: #fff;
    color: var(--muted-ink);
    font: inherit;
    font-size: 0.62rem;
  }
  .icon-btn {
    width: 1.5rem;
    height: 1.5rem;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: #b0b3ba;
    font-size: 0.9rem;
    cursor: pointer;
  }
  .icon-btn.danger:hover {
    background: #fff1f1;
    color: #b42318;
  }
  .invite {
    padding-top: 0.9rem;
    margin-top: 1rem;
    border-top: 1px solid var(--line);
  }
  .invite-search {
    display: flex;
    gap: 0.35rem;
  }
  .invite-search .input {
    min-width: 0;
    flex: 1;
  }
  .search-results {
    display: grid;
    gap: 0.25rem;
    padding: 0;
    margin: 0.5rem 0 0;
    list-style: none;
  }
  .search-results button {
    display: flex;
    width: 100%;
    align-items: center;
    gap: 0.45rem;
    padding: 0.35rem 0.4rem;
    border: 0;
    border-radius: 7px;
    background: #faf9f6;
    color: var(--ink-soft);
    font: inherit;
    font-size: 0.75rem;
    text-align: left;
    cursor: pointer;
  }
  .search-results small {
    color: #a8acb4;
    font-size: 0.6rem;
  }
  .selected {
    margin: 0.45rem 0;
    color: var(--green);
    font-size: 0.72rem;
  }
  .invite-row {
    display: flex;
    gap: 0.35rem;
  }
  .invite-row .select {
    flex: 1;
  }
  .disclosure summary {
    display: flex;
    align-items: center;
    justify-content: space-between;
    color: var(--ink-soft);
    font-size: 0.82rem;
    font-weight: 650;
    cursor: pointer;
    list-style: none;
  }
  .disclosure summary::-webkit-details-marker {
    display: none;
  }
  .disclosure summary span {
    color: #a8acb4;
    font-size: 0.68rem;
  }
  .audit-list,
  .trash-list {
    display: grid;
    gap: 0.45rem;
    padding: 0;
    margin: 0.9rem 0 0;
    list-style: none;
  }
  .audit-list li,
  .trash-list li {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: 0.4rem;
    color: var(--muted-ink);
    font-size: 0.72rem;
  }
  .audit-list strong {
    color: var(--ink-soft);
  }
  .audit-list time {
    color: #b0b3ba;
    font-size: 0.62rem;
  }
  .small {
    font-size: 0.72rem;
  }

  .public-panel,
  .permission-panel {
    padding: 0;
    overflow: hidden;
  }

  .public-panel summary,
  .permission-panel summary {
    padding: 1rem 1.1rem;
    border-bottom: 1px solid #f3f1ec;
  }

  .public-panel summary > span:first-child,
  .permission-panel summary > span:first-child {
    color: var(--ink);
    font-size: 0.86rem;
    font-weight: 700;
  }

  .summary-note {
    color: #a8acb4;
    font-size: 0.65rem !important;
    font-weight: 400;
  }

  .status-pill {
    padding: 0.2rem 0.5rem;
    border-radius: 999px;
    font-size: 0.62rem !important;
    font-weight: 650;
  }

  .status-pill.online {
    background: #e7f4ec;
    color: #2f6b48;
  }

  .status-pill.offline {
    background: #f0f0f2;
    color: #8b8f97;
  }

  .panel-body {
    display: grid;
    gap: 0.75rem;
    padding: 0.9rem 1.1rem 1.1rem;
  }

  .panel-intro {
    margin: 0;
    color: var(--muted-ink);
    font-size: 0.72rem;
    line-height: 1.7;
  }

  .public-url-card {
    display: grid;
    gap: 0.35rem;
    padding: 0.65rem 0.7rem;
    border: 1px solid #ece8e1;
    border-radius: 8px;
    background: #fbfaf8;
  }

  .url-label {
    color: #a3a7af;
    font-size: 0.58rem;
    font-weight: 650;
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }

  .url-line {
    display: flex;
    min-width: 0;
    align-items: center;
    gap: 0.45rem;
  }

  .url-line code {
    overflow: hidden;
    flex: 1;
    min-width: 0;
    color: var(--ink-soft);
    font-size: 0.7rem;
    line-height: 1.5;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .copy-button {
    flex: 0 0 auto;
    padding: 0.25rem 0.5rem;
    border: 1px solid #e7e3dc;
    border-radius: 5px;
    background: #fff;
    color: var(--accent);
    font: inherit;
    font-size: 0.65rem;
    font-weight: 650;
    cursor: pointer;
  }

  .public-note {
    margin: 0;
    color: #2f6b48;
    font-size: 0.7rem;
    line-height: 1.6;
  }

  .public-slug-field {
    gap: 0.35rem;
  }

  .public-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.45rem;
  }

  .danger-text {
    color: #b42318;
  }

  .permission-hint {
    margin: 0;
    color: var(--muted-ink);
    font-size: 0.7rem;
    line-height: 1.65;
  }

  .permission-hint.compact {
    padding-top: 0.55rem;
    border-top: 1px solid #f3f1ec;
    color: #a3a7af;
    font-size: 0.65rem;
  }

  .role-list {
    display: grid;
    gap: 0.5rem;
  }

  .role-row {
    display: flex;
    align-items: flex-start;
    gap: 0.7rem;
    padding: 0.6rem 0.65rem;
    border: 1px solid #f1eee9;
    border-radius: 8px;
    background: #fcfbf9;
  }

  .role-chip {
    flex: 0 0 auto;
    min-width: 3.6rem;
    padding: 0.22rem 0.35rem;
    border-radius: 4px;
    font-size: 0.56rem;
    font-weight: 700;
    letter-spacing: 0.04em;
    text-align: center;
  }

  .role-chip.owner {
    background: #fde8e2;
    color: #b44a31;
  }

  .role-chip.admin {
    background: #e8eefb;
    color: #3d5a9a;
  }

  .role-chip.editor {
    background: #e7f4ec;
    color: #2f6b48;
  }

  .role-chip.viewer {
    background: #f0f0f2;
    color: #6b7280;
  }

  .role-row > div {
    display: grid;
    flex: 1;
    gap: 0.12rem;
    min-width: 0;
  }

  .role-row strong {
    display: block;
    color: var(--ink-soft);
    font-size: 0.74rem;
    line-height: 1.4;
  }

  .role-row small {
    display: block;
    color: var(--muted-ink);
    font-size: 0.66rem;
    line-height: 1.5;
  }

  .permission-link-button {
    justify-self: start;
    padding: 0.3rem 0.55rem;
    border: 1px solid #e7e3dc;
    border-radius: 6px;
    background: #fff;
    color: var(--accent);
    font: inherit;
    font-size: 0.68rem;
    font-weight: 650;
    cursor: pointer;
  }

  @media (max-width: 1000px) {
    .content-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
