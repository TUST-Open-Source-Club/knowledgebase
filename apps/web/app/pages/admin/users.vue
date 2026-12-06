<script setup lang="ts">
  import { ApiError } from '@infrastructure/http/client';
  import { adminApi } from '@infrastructure/http/api';
  import * as XLSX from 'xlsx';
  import type { AdminUser, ImportUsersResult } from '~/types/api';
  definePageMeta({ layout: 'app' });

  useHead({ title: '账号管理' });
  const auth = useAuthStore();
  const route = useRoute();
  const router = useRouter();
  const tab = ref(route.query.tab === 'groups' ? 'groups' : 'users');
  const page = ref(1);
  const pageSize = 20;
  const pageCount = computed(() => Math.max(1, Math.ceil(total.value / pageSize)));
  const users = ref<AdminUser[]>([]);
  const total = ref(0);
  const q = ref('');
  const loading = ref(true);
  const error = ref('');
  const message = ref('');
  const creating = ref(false);
  const importing = ref(false);
  const importFile = ref<File | null>(null);
  const importResult = ref<ImportUsersResult | null>(null);
  const temporaryPasswords = ref<{ email: string; password: string }[]>([]);

  const form = reactive({
    email: '',
    name: '',
    password: '',
    is_site_admin: false,
  });

  async function load(nextPage = page.value) {
    loading.value = true;
    error.value = '';
    try {
      const result = await adminApi.users(q.value.trim(), nextPage, pageSize);
      users.value = result.items;
      total.value = result.total;
      page.value = Math.min(Math.max(nextPage, 1), Math.max(1, Math.ceil(result.total / pageSize)));
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '加载账号失败';
    } finally {
      loading.value = false;
    }
  }

  async function createUser() {
    creating.value = true;
    error.value = '';
    message.value = '';
    try {
      const created = await adminApi.create({
        email: form.email.trim(),
        name: form.name.trim(),
        password: form.password.trim() || undefined,
        is_site_admin: form.is_site_admin,
      });
      if (created.temporary_password) {
        temporaryPasswords.value.unshift({
          email: created.user.email,
          password: created.temporary_password,
        });
        message.value = '账号已创建，请把临时密码发给对方（只展示一次）。';
      } else {
        message.value = '账号已创建。';
      }
      form.email = '';
      form.name = '';
      form.password = '';
      form.is_site_admin = false;
      await load();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '创建账号失败';
    } finally {
      creating.value = false;
    }
  }

  async function toggleAdmin(user: AdminUser) {
    try {
      await adminApi.update(user.id, { is_site_admin: !user.is_site_admin });
      await load();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '修改权限失败';
    }
  }

  async function toggleDisabled(user: AdminUser) {
    if (user.id === auth.user?.id) {
      error.value = '不能禁用当前登录账号';
      return;
    }
    try {
      await adminApi.update(user.id, { is_disabled: !user.is_disabled });
      await load();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '修改状态失败';
    }
  }

  async function resetPassword(user: AdminUser) {
    if (!window.confirm(`重置「${user.name}」的密码？对方会被强制退出。`)) return;
    try {
      const result = await adminApi.resetPassword(user.id);
      temporaryPasswords.value.unshift({ email: user.email, password: result.password });
      message.value = '密码已重置，请把临时密码发给对方。';
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '重置密码失败';
    }
  }

  async function disableUserTotp(user: AdminUser) {
    if (!window.confirm(`关闭「${user.name}」的两步验证？对方会被强制重新登录。`)) return;
    try {
      await adminApi.disableTotp(user.id);
      message.value = `已关闭 ${user.name} 的两步验证`;
      await load();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '关闭两步验证失败';
    }
  }

  async function downloadImportWithPasswords() {
    if (!importFile.value || !importResult.value?.temporary_passwords.length) return;
    try {
      const passwords = new Map(
        importResult.value.temporary_passwords.map((item) => [
          item.email.trim().toLowerCase(),
          item.password,
        ])
      );
      const workbook = XLSX.read(await importFile.value.arrayBuffer(), { type: 'array' });
      const sheetName = workbook.SheetNames[0];
      const sheet = sheetName ? workbook.Sheets[sheetName] : undefined;
      if (!sheet) throw new Error('Excel 中没有工作表');
      const rows = XLSX.utils.sheet_to_json<unknown[]>(sheet, {
        header: 1,
        defval: '',
        blankrows: true,
      });
      let emailColumn = 0;
      let passwordColumn = 2;
      let startRow = 0;
      const header = (rows[0] ?? []).map((cell) => String(cell).trim().toLowerCase());
      const emailIndex = header.findIndex((cell) => cell === 'email' || cell === '邮箱');
      if (emailIndex !== -1) {
        emailColumn = emailIndex;
        const passwordIndex = header.findIndex((cell) => cell === 'password' || cell === '密码');
        passwordColumn = passwordIndex === -1 ? 2 : passwordIndex;
        startRow = 1;
      }
      for (let index = startRow; index < rows.length; index += 1) {
        const row = rows[index] ?? [];
        const email = String(row[emailColumn] ?? '')
          .trim()
          .toLowerCase();
        const password = passwords.get(email);
        if (!password) continue;
        const address = XLSX.utils.encode_cell({ r: index, c: passwordColumn });
        const previous = sheet[address] as { s?: unknown } | undefined;
        sheet[address] = { ...(previous?.s ? { s: previous.s } : {}), t: 's', v: password };
      }
      const base = importFile.value.name.replace(/\.xlsx?$/i, '');
      XLSX.writeFile(workbook, `${base}-with-passwords.xlsx`);
      message.value = '已生成带临时密码的 Excel。';
    } catch (cause) {
      error.value = cause instanceof Error ? cause.message : '生成带密码 Excel 失败';
    }
  }

  async function importAccounts() {
    if (!importFile.value) return;
    importing.value = true;
    error.value = '';
    importResult.value = null;
    try {
      importResult.value = await adminApi.importExcel(importFile.value);
      if (importResult.value.temporary_passwords.length) {
        temporaryPasswords.value.unshift(...importResult.value.temporary_passwords);
      }
      await load();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '导入失败';
    } finally {
      importing.value = false;
    }
  }

  function switchTab(next: 'users' | 'groups') {
    tab.value = next;
    void router.replace({ query: next === 'groups' ? { tab: 'groups' } : {} });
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
        <p class="eyebrow">Administration</p>
        <h1 class="page-title">账号管理</h1>
        <p class="page-sub">
          站点管理员可以创建账号、分配管理员身份、禁用账号、重置密码，或从 Excel 批量导入。
        </p>
      </div>
      <NuxtLink class="btn btn-secondary" to="/admin/site">站点身份</NuxtLink>
    </header>

    <nav class="admin-tabs" aria-label="账号管理分区">
      <button type="button" :class="{ active: tab === 'users' }" @click="switchTab('users')">
        用户账号
      </button>
      <button type="button" :class="{ active: tab === 'groups' }" @click="switchTab('groups')">
        全局用户组
      </button>
    </nav>

    <div v-show="tab === 'users'">
      <p v-if="message" class="note">{{ message }}</p>
      <p v-if="error" class="alert">{{ error }}</p>

      <div class="admin-grid">
        <section class="panel panel-pad">
          <div class="panel-head">
            <h2>手工创建账号</h2>
            <span class="badge">Admin</span>
          </div>
          <form class="admin-form" @submit.prevent="createUser">
            <label class="field"
              ><span>邮箱</span><input v-model="form.email" class="input" type="email" required
            /></label>
            <label class="field"
              ><span>昵称</span
              ><input v-model="form.name" class="input" minlength="2" maxlength="32" required
            /></label>
            <label class="field"
              ><span>初始密码 <em>留空自动生成</em></span
              ><input
                v-model="form.password"
                class="input"
                type="text"
                placeholder="可选，至少 8 位含字母数字"
            /></label>
            <label class="toggle">
              <input v-model="form.is_site_admin" type="checkbox" />
              <span
                ><strong>设为站点管理员</strong><small>管理员可以管理账号与站点身份。</small></span
              >
            </label>
            <button class="btn btn-primary" type="submit" :disabled="creating">
              {{ creating ? '创建中…' : '创建账号' }}
            </button>
          </form>
        </section>

        <section class="panel panel-pad">
          <div class="panel-head">
            <h2>Excel 批量导入</h2>
            <span class="meta">.xlsx / .xls</span>
          </div>
          <p class="hint">
            列顺序：<code>email | name | password（可选） | is_site_admin（可选）</code
            >。第一行可以是表头，密码留空会自动生成。
          </p>
          <a class="template-link" href="/account-import-template.xlsx" download>下载 Excel 模板</a>
          <input
            class="input file-input"
            type="file"
            accept=".xlsx,.xls"
            @change="importFile = ($event.target as HTMLInputElement).files?.[0] ?? null"
          />
          <button
            class="btn btn-secondary"
            type="button"
            :disabled="!importFile || importing"
            @click="importAccounts"
          >
            {{ importing ? '导入中…' : '开始导入' }}
          </button>
          <div v-if="importResult" class="import-result">
            <p>
              成功 <strong>{{ importResult.created }}</strong> 个，跳过
              <strong>{{ importResult.skipped }}</strong> 个。
            </p>
            <button
              v-if="importResult.temporary_passwords.length"
              class="btn btn-secondary btn-sm"
              type="button"
              @click="downloadImportWithPasswords"
            >
              下载带密码的 Excel
            </button>
            <ul v-if="importResult.errors.length">
              <li v-for="item in importResult.errors" :key="`${item.row}-${item.email}`">
                第 {{ item.row }} 行 {{ item.email }}：{{ item.message }}
              </li>
            </ul>
          </div>
        </section>
      </div>

      <section v-if="temporaryPasswords.length" class="panel panel-pad passwords">
        <div class="panel-head">
          <h2>临时密码</h2>
          <span class="badge">只展示一次</span>
        </div>
        <ul>
          <li v-for="item in temporaryPasswords" :key="`${item.email}-${item.password}`">
            <span>{{ item.email }}</span
            ><code>{{ item.password }}</code>
          </li>
        </ul>
      </section>

      <section class="panel panel-pad users-panel">
        <div class="panel-head users-head">
          <div>
            <h2>用户列表</h2>
            <span class="meta">共 {{ total }} 个账号</span>
          </div>
          <form class="user-search" @submit.prevent="load(1)">
            <input v-model="q" class="input" placeholder="搜索邮箱或昵称" />
            <button class="btn btn-secondary btn-sm" type="submit">搜索</button>
          </form>
        </div>

        <div class="users-table-wrap">
          <table class="users-table">
            <thead>
              <tr>
                <th>用户</th>
                <th>邮箱</th>
                <th>权限</th>
                <th>状态</th>
                <th>创建时间</th>
                <th>操作</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="user in users" :key="user.id" :class="{ disabled: user.is_disabled }">
                <td>
                  <span class="user-cell"
                    ><span class="avatar">{{ user.name.slice(0, 1) }}</span
                    ><strong>{{ user.name }}</strong></span
                  >
                </td>
                <td class="email">{{ user.email }}</td>
                <td>
                  <button
                    class="badge"
                    :class="user.is_site_admin ? 'badge-green' : 'badge-ink'"
                    type="button"
                    :disabled="user.id === auth.user?.id"
                    @click="toggleAdmin(user)"
                  >
                    {{ user.is_site_admin ? '站点管理员' : '普通用户' }}
                  </button>
                </td>
                <td>
                  <span class="badge" :class="user.is_disabled ? 'badge' : 'badge-ink'">{{
                    user.is_disabled ? '已禁用' : '正常'
                  }}</span>
                  <span v-if="user.totp_enabled" class="badge badge-green">2FA</span>
                </td>
                <td class="meta">{{ new Date(user.created_at).toLocaleDateString() }}</td>
                <td class="actions">
                  <button class="btn btn-ghost btn-sm" type="button" @click="resetPassword(user)">
                    重置密码
                  </button>
                  <button
                    v-if="user.totp_enabled"
                    class="btn btn-ghost btn-sm"
                    type="button"
                    @click="disableUserTotp(user)"
                  >
                    关闭 2FA
                  </button>
                  <button
                    class="btn btn-ghost btn-sm"
                    type="button"
                    :disabled="user.id === auth.user?.id"
                    @click="toggleDisabled(user)"
                  >
                    {{ user.is_disabled ? '启用' : '禁用' }}
                  </button>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
        <p v-if="!loading && users.length === 0" class="empty-state">
          <strong>没有匹配的账号</strong><span>换个关键词，或创建第一个账号。</span>
        </p>
        <div v-if="pageCount > 1" class="admin-pager">
          <button type="button" :disabled="page <= 1" @click="load(page - 1)">上一页</button>
          <span>{{ page }} / {{ pageCount }} · 共 {{ total }} 个</span>
          <button type="button" :disabled="page >= pageCount" @click="load(page + 1)">
            下一页
          </button>
        </div>
      </section>
    </div>

    <AdminGroupsPanel v-if="tab === 'groups'" />
  </section>
</template>

<style scoped>
  .admin-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 1rem;
    align-items: start;
  }
  .admin-form {
    display: grid;
    gap: 0.7rem;
    margin-top: 1rem;
  }
  .admin-form em {
    color: #b4b7bd;
    font-style: normal;
    font-weight: 400;
  }
  .toggle {
    display: flex;
    align-items: flex-start;
    gap: 0.5rem;
    cursor: pointer;
  }
  .toggle input {
    margin-top: 0.2rem;
    accent-color: var(--accent);
  }
  .toggle span {
    display: grid;
    gap: 0.1rem;
  }
  .toggle strong {
    color: var(--ink-soft);
    font-size: 0.76rem;
  }
  .toggle small {
    color: var(--muted-ink);
    font-size: 0.68rem;
  }
  .hint {
    color: var(--muted-ink);
    font-size: 0.74rem;
    line-height: 1.7;
  }
  .hint code {
    padding: 0.1rem 0.3rem;
    border-radius: 4px;
    background: #f0eee9;
    font-size: 0.7rem;
  }
  .template-link {
    display: inline-block;
    margin: 0.7rem 0 0.2rem;
    color: var(--accent);
    font-size: 0.74rem;
    font-weight: 650;
    text-decoration: none;
  }
  .file-input {
    margin: 0.8rem 0 0.6rem;
    padding: 0.5rem;
  }
  .import-result {
    padding: 0.7rem 0.8rem;
    margin-top: 0.8rem;
    border-radius: 8px;
    background: #faf9f6;
    color: var(--muted-ink);
    font-size: 0.74rem;
  }
  .import-result p {
    margin: 0;
  }
  .import-result ul {
    padding-left: 1rem;
    margin: 0.4rem 0 0;
  }
  .import-result li {
    margin: 0.2rem 0;
    color: #b44a31;
  }
  .passwords {
    margin-top: 1rem;
  }
  .passwords ul {
    display: grid;
    gap: 0.35rem;
    padding: 0;
    margin: 0.8rem 0 0;
    list-style: none;
  }
  .passwords li {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
    align-items: center;
    color: var(--muted-ink);
    font-size: 0.78rem;
  }
  .passwords code {
    padding: 0.15rem 0.35rem;
    border-radius: 4px;
    background: #f0eee9;
    color: var(--ink-soft);
  }
  .admin-tabs {
    display: inline-flex;
    gap: 0.25rem;
    padding: 0.25rem;
    margin: 0 0 1rem;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: #faf9f6;
  }
  .admin-tabs button {
    padding: 0.4rem 0.7rem;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--muted-ink);
    font: inherit;
    font-size: 0.74rem;
    cursor: pointer;
  }
  .admin-tabs button.active {
    background: #fff;
    box-shadow: var(--shadow-sm);
    color: var(--ink);
    font-weight: 650;
  }
  .users-table-wrap {
    max-height: 460px;
    overflow: auto;
    scrollbar-width: thin;
    border-radius: 8px;
  }
  .users-table thead {
    position: sticky;
    z-index: 1;
    top: 0;
    background: #fff;
  }
  .admin-pager {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    padding-top: 0.7rem;
    margin-top: 0.5rem;
    border-top: 1px solid #f3f1ec;
    color: var(--muted-ink);
    font-size: 0.7rem;
  }
  .admin-pager button {
    padding: 0.25rem 0.55rem;
    border: 1px solid #e7e3dc;
    border-radius: 5px;
    background: #fff;
    color: var(--ink-soft);
    font: inherit;
    font-size: 0.68rem;
    cursor: pointer;
  }
  .admin-pager button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .users-panel {
    margin-top: 1rem;
  }
  .users-head {
    margin-bottom: 0.8rem;
  }
  .users-head h2 {
    margin: 0;
  }
  .user-search {
    display: flex;
    gap: 0.4rem;
  }
  .user-search .input {
    width: 14rem;
  }
  .users-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.78rem;
  }
  .users-table th {
    padding: 0.55rem 0.5rem;
    border-bottom: 1px solid var(--line);
    color: #9ca0a8;
    font-size: 0.65rem;
    font-weight: 650;
    letter-spacing: 0.06em;
    text-align: left;
    text-transform: uppercase;
  }
  .users-table td {
    padding: 0.65rem 0.5rem;
    border-bottom: 1px solid #f3f1ec;
    color: var(--ink-soft);
  }
  .users-table tr.disabled {
    opacity: 0.55;
  }
  .user-cell {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
  }
  .email {
    color: var(--muted-ink);
  }
  .actions {
    white-space: nowrap;
  }
  .badge {
    border: 0;
    cursor: pointer;
  }
  .badge:disabled {
    cursor: default;
  }
  @media (max-width: 900px) {
    .admin-grid {
      grid-template-columns: 1fr;
    }
    .users-table {
      display: block;
      overflow-x: auto;
    }
  }
</style>
