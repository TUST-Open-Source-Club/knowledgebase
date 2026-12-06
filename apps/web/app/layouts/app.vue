<script setup lang="ts">
  import { computed, onMounted, ref, watch } from 'vue';
  import { documentApi, spaceApi } from '@infrastructure/http/api';
  import type { DocumentMeta, Space } from '~/types/api';
  import { roleLabel } from '~/utils/permissions';

  const site = await useSiteSettings();
  const auth = useAuthStore();
  const route = useRoute();
  const { spaces, loading, refresh: refreshSpaces } = useSpaceList();
  const menuOpen = ref(false);
  const sidebarDocs = useState<DocumentMeta[]>('sidebar-docs', () => []);
  const sidebarSpaceId = useState<string>('sidebar-space-id', () => '');
  const treeMenu = ref<{ x: number; y: number; doc: DocumentMeta } | null>(null);
  const spaceMenu = ref<{ x: number; y: number; space: Space } | null>(null);

  const currentSpace = computed(() =>
    spaces.value.find((space) => route.path.startsWith(`/spaces/${space.id}`))
  );
  const initials = computed(() => (auth.user?.name ?? '知').slice(0, 1).toUpperCase());
  interface SidebarDoc {
    doc: DocumentMeta;
    depth: number;
  }

  const activeDocId = computed(() =>
    route.path.startsWith('/documents/') ? String(route.params.id) : ''
  );
  const sidebarSpace = computed(() =>
    spaces.value.find((space) => space.id === sidebarSpaceId.value)
  );
  const sidebarTree = computed<SidebarDoc[]>(() => {
    const children = new Map<string, DocumentMeta[]>();
    for (const doc of sidebarDocs.value) {
      const key = doc.parent_id ?? 'root';
      const list = children.get(key) ?? [];
      list.push(doc);
      children.set(key, list);
    }
    const sortNodes = (nodes: DocumentMeta[]) =>
      nodes.sort((a, b) => a.sort_order - b.sort_order || a.title.localeCompare(b.title));
    const result: SidebarDoc[] = [];
    const walk = (parent: string, depth: number) => {
      for (const doc of sortNodes(children.get(parent) ?? [])) {
        result.push({ doc, depth });
        walk(doc.id, depth + 1);
      }
    };
    walk('root', 0);
    return result;
  });

  const sectionLabel = computed(() => {
    if (route.path.startsWith('/documents')) return '文档';
    if (route.path.startsWith('/search')) return '全文搜索';
    if (route.path.startsWith('/settings')) return '账号设置';
    if (route.path === '/admin/site') return '站点身份';
    if (route.path === '/admin/users') return '账号管理';
    if (route.path === '/admin/groups') return '用户组';
    if (route.path.startsWith('/admin')) return '系统管理';
    return '工作台';
  });
  useHead(() => ({ link: [{ rel: 'icon', href: site.value.logo_url || '/icon/favicon.svg' }] }));

  async function loadSpaces() {
    await refreshSpaces();
  }

  async function refreshSidebarDocs() {
    if (!sidebarSpaceId.value) return;
    try {
      sidebarDocs.value = (await spaceApi.documents(sidebarSpaceId.value, 1, 200)).items;
    } catch {
      // 保持当前树
    }
  }

  async function renameTreeDoc() {
    const doc = treeMenu.value?.doc;
    if (!doc) return;
    const title = window.prompt('重命名文档', doc.title);
    if (!title?.trim()) return;
    try {
      await documentApi.update(doc.id, { title: title.trim() });
      await refreshSidebarDocs();
    } catch {
      // 错误由页面提示；这里保持菜单关闭
    }
  }

  async function copyDocLink() {
    const doc = treeMenu.value?.doc;
    if (!doc) return;
    const url = `${window.location.origin}/documents/${doc.id}`;
    try {
      await navigator.clipboard.writeText(url);
    } catch {
      window.prompt('复制文档链接', url);
    }
  }

  async function exportTreeDoc() {
    const doc = treeMenu.value?.doc;
    if (!doc) return;
    try {
      const detail = await documentApi.content(doc.id);
      const blob = new Blob([detail.content], { type: 'text/markdown;charset=utf-8' });
      const url = URL.createObjectURL(blob);
      const link = document.createElement('a');
      link.href = url;
      link.download = `${doc.title.replace(/[\\/:*?"<>|]/g, '_')}.md`;
      link.click();
      URL.revokeObjectURL(url);
    } catch {
      // 保持静默
    }
  }

  async function deleteTreeDoc() {
    const doc = treeMenu.value?.doc;
    if (!doc) return;
    if (!window.confirm(`删除「${doc.title}」？`)) return;
    try {
      await documentApi.remove(doc.id);
      if (String(route.params.id) === doc.id) {
        await navigateTo(`/spaces/${sidebarSpaceId.value}`);
      } else {
        await refreshSidebarDocs();
      }
    } catch {
      // 保持静默
    }
  }

  const treeMenuItems = computed(() => {
    const doc = treeMenu.value?.doc;
    if (!doc) return [];
    return [
      { label: '重命名', icon: '✎', run: renameTreeDoc },
      { label: '编辑文档', icon: '↗', run: () => navigateTo(`/documents/${doc.id}`) },
      { label: '复制链接', icon: '⧉', run: copyDocLink },
      {
        label: '在新标签页打开',
        icon: '◫',
        run: () => window.open(`/documents/${doc.id}`, '_blank'),
      },
      { label: '导出 Markdown', icon: '⇩', run: exportTreeDoc },
      { label: '删除', icon: '🗑', danger: true, run: deleteTreeDoc },
    ];
  });

  function openTreeMenu(event: MouseEvent, doc: DocumentMeta) {
    event.preventDefault();
    event.stopPropagation();
    spaceMenu.value = null;
    treeMenu.value = { x: event.clientX, y: event.clientY, doc };
  }

  async function renameSidebarSpace() {
    const space = spaceMenu.value?.space;
    if (!space) return;
    const name = window.prompt('重命名知识库', space.name);
    if (!name?.trim()) return;
    try {
      await spaceApi.update(space.id, { name: name.trim() });
      await loadSpaces();
    } catch {
      // 保持静默
    }
  }

  async function deleteSidebarSpace() {
    const space = spaceMenu.value?.space;
    if (!space) return;
    if (!window.confirm(`删除知识库「${space.name}」？空间内所有文档都会删除。`)) return;
    try {
      await spaceApi.remove(space.id);
      await loadSpaces();
      if (route.path.startsWith(`/spaces/${space.id}`) || route.path.startsWith('/documents/')) {
        await navigateTo('/spaces');
      }
    } catch {
      // 保持静默
    }
  }

  function openSpaceMenu(event: MouseEvent, space: Space) {
    event.preventDefault();
    event.stopPropagation();
    treeMenu.value = null;
    spaceMenu.value = { x: event.clientX, y: event.clientY, space };
  }

  const spaceMenuItems = computed(() => {
    const space = spaceMenu.value?.space;
    if (!space) return [];
    return [
      { label: '打开知识库', icon: '↗', run: () => navigateTo(`/spaces/${space.id}`) },
      { label: '重命名', icon: '✎', run: renameSidebarSpace },
      ...(space.my_role === 'OWNER'
        ? [{ label: '删除知识库', icon: '🗑', danger: true, run: deleteSidebarSpace }]
        : []),
    ];
  });

  async function logout() {
    await auth.logout();
    await navigateTo('/login');
  }

  watch(
    () => route.path,
    () => {
      menuOpen.value = false;
      void loadSpaces();
    }
  );

  onMounted(async () => {
    await auth.init();
    await loadSpaces();
    loading.value = false;
  });
</script>

<template>
  <div class="app-shell">
    <aside class="sidebar" :class="{ open: menuOpen }">
      <NuxtLink class="brand" to="/spaces">
        <img :src="site.logo_url || '/icon/favicon.svg'" alt="" class="brand-mark" />
        <span>
          <strong>{{ site.site_short_name }}</strong>
          <small>{{ site.site_subtitle }}</small>
        </span>
      </NuxtLink>

      <NuxtLink class="new-space" to="/spaces">
        <span class="plus">+</span>
        新建 / 浏览空间
      </NuxtLink>

      <nav class="main-nav" aria-label="主导航">
        <NuxtLink to="/spaces" class="nav-item" :class="{ active: route.path === '/spaces' }">
          <span class="nav-icon">⌂</span>
          工作台
        </NuxtLink>
        <NuxtLink to="/settings" class="nav-item" :class="{ active: route.path === '/settings' }">
          <span class="nav-icon">⚙</span>
          账号设置
        </NuxtLink>
      </nav>

      <div v-if="auth.user?.is_site_admin" class="system-nav">
        <p class="sidebar-label">系统管理</p>
        <NuxtLink
          to="/admin/site"
          class="nav-item"
          :class="{ active: route.path === '/admin/site' }"
        >
          <span class="nav-icon">◈</span>
          站点身份
        </NuxtLink>
        <NuxtLink
          to="/admin/users"
          class="nav-item"
          :class="{ active: route.path === '/admin/users' }"
        >
          <span class="nav-icon">☷</span>
          账号管理
        </NuxtLink>
      </div>

      <div class="sidebar-section">
        <template v-if="activeDocId && sidebarTree.length">
          <p class="sidebar-label">
            <span>{{ sidebarSpace?.name || '文档树' }}</span>
            <NuxtLink v-if="sidebarSpaceId" :to="`/spaces/${sidebarSpaceId}`" class="back-space"
              >返回空间</NuxtLink
            >
          </p>
          <div class="doc-tree">
            <NuxtLink
              v-for="item in sidebarTree"
              :key="item.doc.id"
              :to="`/documents/${item.doc.id}`"
              class="doc-tree-item"
              :class="{ active: item.doc.id === activeDocId }"
              :style="{ paddingLeft: `${0.55 + item.depth * 0.85}rem` }"
              @contextmenu.prevent.stop="openTreeMenu($event, item.doc)"
            >
              <span class="doc-tree-dot" />
              <span class="doc-tree-name">{{ item.doc.title }}</span>
            </NuxtLink>
          </div>
        </template>

        <template v-else>
          <p class="sidebar-label">
            我的空间 <span>{{ spaces.length }}</span>
          </p>
          <div class="space-list">
            <NuxtLink
              v-for="space in spaces"
              :key="space.id"
              :to="`/spaces/${space.id}`"
              class="space-item"
              :class="{ active: currentSpace?.id === space.id }"
              @contextmenu.prevent.stop="openSpaceMenu($event, space)"
            >
              <span class="space-symbol">{{ space.name.slice(0, 1) }}</span>
              <span class="space-name">{{ space.name }}</span>
              <span class="space-role">{{ roleLabel(space.my_role) }}</span>
            </NuxtLink>
            <p v-if="!loading && spaces.length === 0" class="sidebar-empty">还没有空间</p>
          </div>
        </template>
      </div>

      <div class="sidebar-foot">
        <div class="user-card">
          <span class="avatar">{{ initials }}</span>
          <span class="user-text">
            <strong>{{ auth.user?.name || '未登录' }}</strong>
            <small>{{ auth.user?.email || '登录后同步空间' }}</small>
          </span>
          <button class="logout" type="button" title="退出登录" @click="logout">
            <span class="logout-icon">⇥</span>
            退出
          </button>
        </div>
        <p class="org">
          <a :href="site.creator_url" target="_blank" rel="noreferrer">{{ site.creator_name }}</a>
        </p>
      </div>
    </aside>

    <div v-if="menuOpen" class="scrim" @click="menuOpen = false" />

    <div class="app-main">
      <header class="topbar">
        <div class="topbar-left">
          <button class="menu-toggle" type="button" aria-label="打开菜单" @click="menuOpen = true">
            ☰
          </button>
          <nav class="crumbs" aria-label="面包屑">
            <NuxtLink to="/spaces">知识库</NuxtLink>
            <template v-if="currentSpace">
              <span>/</span>
              <NuxtLink :to="`/spaces/${currentSpace.id}`">{{ currentSpace.name }}</NuxtLink>
            </template>
            <template v-else>
              <span>/</span>
              <span>{{ sectionLabel }}</span>
            </template>
          </nav>
        </div>
        <div class="topbar-right">
          <GlobalSearch />
          <NuxtLink class="top-user" to="/settings">
            <span class="avatar">{{ initials }}</span>
            <span>{{ auth.user?.name || '账号' }}</span>
          </NuxtLink>
        </div>
      </header>
      <main class="app-content">
        <slot />
      </main>
    </div>

    <ContextMenu
      v-if="treeMenu"
      :x="treeMenu.x"
      :y="treeMenu.y"
      :items="treeMenuItems"
      @close="treeMenu = null"
    />
    <ContextMenu
      v-if="spaceMenu"
      :x="spaceMenu.x"
      :y="spaceMenu.y"
      :items="spaceMenuItems"
      @close="spaceMenu = null"
    />
  </div>
</template>

<style scoped>
  .app-shell {
    min-height: 100dvh;
    background: var(--paper);
  }

  .sidebar {
    position: fixed;
    z-index: 40;
    inset: 0 auto 0 0;
    display: flex;
    width: 258px;
    flex-direction: column;
    padding: 1.2rem 0.9rem 1rem;
    border-right: 1px solid var(--line);
    background: #fbfaf8;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 0.65rem;
    padding: 0.2rem 0.55rem 1.1rem;
    color: var(--ink);
    text-decoration: none;
  }
  .brand-mark {
    width: 34px;
    height: 34px;
    border-radius: 10px;
  }
  .brand span {
    display: grid;
    gap: 0.05rem;
  }
  .brand strong {
    font-size: 1rem;
    letter-spacing: 0.04em;
  }
  .brand small {
    color: var(--muted-ink);
    font-size: 0.62rem;
    letter-spacing: 0.12em;
    text-transform: uppercase;
  }

  .new-space {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.65rem 0.75rem;
    margin-bottom: 1.1rem;
    border: 1px dashed var(--line-strong);
    border-radius: var(--radius-md);
    color: var(--ink-soft);
    font-size: 0.82rem;
    font-weight: 650;
    text-decoration: none;
    transition:
      border-color 0.15s ease,
      background 0.15s ease;
  }
  .new-space:hover {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: #b44a31;
  }
  .plus {
    display: grid;
    width: 20px;
    height: 20px;
    place-items: center;
    border-radius: 6px;
    background: var(--ink);
    color: #fff;
    font-size: 0.9rem;
    line-height: 1;
  }

  .main-nav {
    display: grid;
    gap: 0.15rem;
  }
  .nav-item {
    display: flex;
    align-items: center;
    gap: 0.65rem;
    padding: 0.58rem 0.7rem;
    border-radius: 9px;
    color: var(--ink-soft);
    font-size: 0.84rem;
    text-decoration: none;
  }
  .nav-item:hover {
    background: rgb(23 27 37 / 4%);
    color: var(--ink);
  }
  .nav-item.active {
    background: var(--ink);
    color: #fff;
  }
  .nav-icon {
    width: 1.05rem;
    color: inherit;
    font-size: 0.95rem;
    text-align: center;
    opacity: 0.8;
  }

  .system-nav {
    padding-top: 0.9rem;
    margin-top: 0.9rem;
    border-top: 1px solid var(--line);
  }
  .sidebar-section {
    display: flex;
    min-height: 0;
    flex: 1;
    flex-direction: column;
    margin-top: 1.1rem;
  }
  .sidebar-label {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 0.7rem;
    margin: 0 0 0.45rem;
    color: #9a9ea7;
    font-size: 0.66rem;
    font-weight: 750;
    letter-spacing: 0.12em;
    text-transform: uppercase;
  }
  .sidebar-label span {
    color: #b8bbc2;
  }
  .space-list {
    display: grid;
    gap: 0.15rem;
    overflow-y: auto;
  }
  .space-item {
    display: flex;
    align-items: center;
    gap: 0.55rem;
    padding: 0.5rem 0.55rem;
    border-radius: 9px;
    color: var(--ink-soft);
    font-size: 0.8rem;
    text-decoration: none;
  }
  .space-item:hover {
    background: rgb(23 27 37 / 4%);
  }
  .space-item.active {
    background: #fff;
    box-shadow: var(--shadow-sm);
    color: var(--ink);
  }
  .space-symbol {
    display: grid;
    width: 24px;
    height: 24px;
    flex: 0 0 24px;
    place-items: center;
    border-radius: 7px;
    background: var(--accent-soft);
    color: #b44a31;
    font-size: 0.72rem;
    font-weight: 750;
  }
  .space-name {
    overflow: hidden;
    flex: 1;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .space-role {
    color: #b3b6bd;
    font-size: 0.58rem;
    letter-spacing: 0.04em;
  }
  .sidebar-empty {
    padding: 0.5rem 0.7rem;
    color: #b3b6bd;
    font-size: 0.75rem;
  }
  .back-space {
    color: var(--accent);
    font-size: 0.62rem;
    font-weight: 650;
    text-decoration: none;
    letter-spacing: 0;
    text-transform: none;
  }
  .doc-tree {
    display: grid;
    gap: 0.05rem;
    overflow-y: auto;
  }
  .doc-tree-item {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    padding: 0.42rem 0.55rem;
    border-radius: 7px;
    color: var(--ink-soft);
    font-size: 0.75rem;
    text-decoration: none;
  }
  .doc-tree-item:hover {
    background: rgb(23 27 37 / 4%);
  }
  .doc-tree-item.active {
    background: #fff;
    box-shadow: var(--shadow-sm);
    color: var(--ink);
    font-weight: 600;
  }
  .doc-tree-dot {
    width: 5px;
    height: 5px;
    flex: 0 0 5px;
    border-radius: 2px;
    background: #d4d0c8;
  }
  .doc-tree-item.active .doc-tree-dot {
    background: var(--accent);
  }
  .doc-tree-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .sidebar-foot {
    padding-top: 0.9rem;
    border-top: 1px solid var(--line);
  }
  .user-card {
    display: flex;
    align-items: center;
    gap: 0.55rem;
    padding: 0.45rem 0.5rem;
    border-radius: 10px;
  }
  .user-text {
    display: grid;
    min-width: 0;
    flex: 1;
    gap: 0.08rem;
  }
  .user-text strong {
    overflow: hidden;
    font-size: 0.78rem;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .user-text small {
    overflow: hidden;
    color: var(--muted-ink);
    font-size: 0.63rem;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .logout {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
    padding: 0.32rem 0.5rem;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: #fff;
    color: var(--muted-ink);
    font-size: 0.66rem;
    white-space: nowrap;
    cursor: pointer;
  }
  .logout-icon {
    color: #b44a31;
    font-size: 0.8rem;
  }
  .logout:hover {
    background: rgb(23 27 37 / 5%);
    color: var(--ink);
  }
  .org {
    padding: 0 0.5rem;
    margin: 0.65rem 0 0;
    color: #b3b6bd;
    font-size: 0.58rem;
    letter-spacing: 0.02em;
  }

  .app-main {
    min-height: 100dvh;
    margin-left: 258px;
  }
  .topbar {
    position: sticky;
    z-index: 30;
    top: 0;
    display: flex;
    height: 62px;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    padding: 0 2rem;
    border-bottom: 1px solid var(--line);
    background: rgb(246 245 242 / 88%);
    backdrop-filter: blur(14px);
  }
  .topbar-left {
    display: flex;
    min-width: 0;
    align-items: center;
    gap: 0.8rem;
  }
  .menu-toggle {
    display: none;
    padding: 0.35rem 0.45rem;
    border: 1px solid var(--line);
    border-radius: 7px;
    background: #fff;
    font-size: 0.9rem;
    cursor: pointer;
  }
  .crumbs {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    overflow: hidden;
    color: var(--muted-ink);
    font-size: 0.76rem;
    white-space: nowrap;
  }
  .crumbs a {
    color: var(--muted-ink);
    text-decoration: none;
  }
  .crumbs a:hover {
    color: var(--ink);
  }
  .crumbs span {
    color: #c2c4ca;
  }
  .topbar-right {
    display: flex;
    align-items: center;
    gap: 0.55rem;
  }
  .top-search {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    padding: 0.45rem 0.7rem;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: #fff;
    color: var(--muted-ink);
    font-size: 0.75rem;
    text-decoration: none;
  }
  .top-search:hover {
    border-color: var(--line-strong);
    color: var(--ink-soft);
  }
  .top-user {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    padding: 0.25rem 0.35rem 0.25rem 0.25rem;
    border-radius: 999px;
    color: var(--ink-soft);
    font-size: 0.75rem;
    text-decoration: none;
  }
  .top-user:hover {
    background: rgb(23 27 37 / 4%);
  }
  .app-content {
    min-height: calc(100dvh - 62px);
  }

  .scrim {
    position: fixed;
    z-index: 35;
    inset: 0;
    background: rgb(23 27 37 / 30%);
    backdrop-filter: blur(2px);
  }

  @media (max-width: 1100px) {
    .sidebar {
      transform: translateX(-100%);
      transition: transform 0.2s ease;
    }
    .sidebar.open {
      transform: translateX(0);
    }
    .app-main {
      margin-left: 0;
    }
    .menu-toggle {
      display: inline-flex;
    }
    .topbar {
      padding: 0 1rem;
    }
    .top-user span:last-child {
      display: none;
    }
  }

  @media (max-width: 640px) {
    .top-search {
      display: none;
    }
    .crumbs {
      font-size: 0.7rem;
    }
  }
</style>
