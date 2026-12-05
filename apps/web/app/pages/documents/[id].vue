<script setup lang="ts">
  import { ApiError, apiOrigin } from '@infrastructure/http/client';
  import { commentApi, documentApi, mediaApi, spaceApi } from '@infrastructure/http/api';
  import type { Comment, DocumentContent, DocumentMeta, VersionMeta } from '~/types/api';
  definePageMeta({ layout: 'app' });

  const route = useRoute();
  const docId = computed(() => String(route.params.id));

  const meta = ref<DocumentMeta | null>(null);
  useHead(() => ({ title: meta.value?.title || '文档' }));
  const content = ref('');
  const savedContent = ref('');
  const revision = ref(0);
  const dirty = ref(false);
  const saving = ref(false);
  const uploading = ref(false);
  const status = ref('');
  const error = ref('');
  const conflict = ref<number | null>(null);
  const loading = ref(true);
  const titleDraft = ref('');
  const spaceRole = ref('');
  const contextMenu = ref<{ x: number; y: number } | null>(null);

  const versions = ref<VersionMeta[]>([]);
  const versionPage = ref(1);
  const versionPageSize = 10;
  const versionTotal = ref(0);
  const versionPages = computed(() => Math.max(1, Math.ceil(versionTotal.value / versionPageSize)));
  const preview = ref<DocumentContent | null>(null);
  const diffText = ref('');
  const comments = ref<Comment[]>([]);
  const commentBody = ref('');
  const anchorStart = ref(0);
  const anchorEnd = ref(1);
  const commentError = ref('');
  const shareUrl = ref('');
  const shareBusy = ref(false);
  const auth = useAuthStore();
  const sidebarDocs = useState<DocumentMeta[]>('sidebar-docs', () => []);
  const sidebarSpaceId = useState<string>('sidebar-space-id', () => '');
  const draftAvailable = ref(false);
  const draftContent = ref('');
  const draftKey = computed(() => `kb.draft.${docId.value}`);

  let autosaveTimer: ReturnType<typeof setInterval> | null = null;

  function repairMarkdown(value: string) {
    // 旧编辑器把表格/公式里的特殊字符转义后存入了正文，读取时还原，
    // 让 Milkdown 的 GFM / remark-math 解析器重新识别。
    if (!value.includes('\\|') && !value.includes('\\$') && !value.includes('<br')) return value;
    const lines = value.split('\n');
    const repaired: string[] = [];
    for (let i = 0; i < lines.length; i += 1) {
      const line = lines[i] ?? '';
      repaired.push(line);
      if (!line.includes('\\|') || !/^\s*\\?\|.*\\?\|\s*$/.test(line)) continue;
      if (line.includes('<br')) continue;
      const nextIndex = lines.findIndex((candidate, index) => index > i && candidate.trim() !== '');
      const next = nextIndex === -1 ? '' : (lines[nextIndex]?.trim() ?? '');
      if (next.startsWith('|')) continue;
      const columns = line.replace(/\\\|/g, '|').split('|').slice(1, -1).length;
      if (columns > 0)
        repaired.push(`| ${Array.from({ length: columns }, () => '---').join(' | ')} |`);
    }
    return repaired
      .join('\n')
      .replace(/\\\|/g, '|')
      .replace(/\\\$/g, '$')
      .replace(/\\_/g, '_')
      .replace(/<br\s*\/?>/gi, '\n');
  }

  async function load() {
    loading.value = true;
    error.value = '';
    try {
      const [metaResult, contentResult, versionResult, commentResult] = await Promise.all([
        documentApi.get(docId.value),
        documentApi.content(docId.value),
        documentApi.versions(docId.value, 1, versionPageSize),
        commentApi.list(docId.value),
      ]);
      meta.value = metaResult;
      titleDraft.value = metaResult.title;
      sidebarSpaceId.value = metaResult.space_id;
      try {
        const [docs, space] = await Promise.all([
          spaceApi.documents(metaResult.space_id, 1, 200),
          spaceApi.get(metaResult.space_id),
        ]);
        sidebarDocs.value = docs.items;
        spaceRole.value = space.my_role;
      } catch {
        sidebarDocs.value = [];
      }
      content.value = repairMarkdown(contentResult.content);
      savedContent.value = content.value;
      revision.value = contentResult.revision;
      versions.value = versionResult.items;
      versionTotal.value = versionResult.total;
      versionPage.value = 1;
      comments.value = commentResult;
      dirty.value = false;
      const draft = readDraft();
      if (draft && draft.content !== contentResult.content) {
        draftAvailable.value = true;
        draftContent.value = draft.content;
        status.value = '发现本地草稿';
      } else {
        draftAvailable.value = false;
        draftContent.value = '';
      }
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '加载文档失败';
    } finally {
      loading.value = false;
    }
  }

  function onChange(value: string) {
    content.value = value;
    dirty.value = value !== savedContent.value;
    status.value = dirty.value ? '有未保存修改' : '已保存';
    writeDraft(value);
  }

  function readDraft(): { content: string } | null {
    try {
      const raw = window.localStorage.getItem(draftKey.value);
      if (!raw) return null;
      const parsed = JSON.parse(raw) as { content?: string };
      return typeof parsed.content === 'string' ? { content: parsed.content } : null;
    } catch {
      return null;
    }
  }

  function writeDraft(value: string): void {
    try {
      window.localStorage.setItem(
        draftKey.value,
        JSON.stringify({ content: value, at: Date.now() })
      );
    } catch {
      // localStorage 不可用时忽略；服务端保存仍是主链路。
    }
  }

  function clearDraft(): void {
    try {
      window.localStorage.removeItem(draftKey.value);
    } catch {
      // 忽略。
    }
    draftAvailable.value = false;
    draftContent.value = '';
  }

  function restoreDraft(): void {
    content.value = draftContent.value;
    dirty.value = content.value !== savedContent.value;
    status.value = '已恢复本地草稿';
    draftAvailable.value = false;
  }

  async function saveNow(manual = true) {
    if (saving.value || (!dirty.value && !manual)) return;
    saving.value = true;
    status.value = manual ? '保存中…' : '自动保存中…';
    error.value = '';
    try {
      const result = await documentApi.patchContent(
        docId.value,
        revision.value,
        content.value,
        savedContent.value,
        manual
      );
      revision.value = result.revision;
      savedContent.value = content.value;
      dirty.value = false;
      conflict.value = null;
      clearDraft();
      status.value = manual ? '已保存版本' : '已自动保存';
      if (manual) await loadVersions(1);
    } catch (cause) {
      if (cause instanceof ApiError && cause.code === 'CONFLICT') {
        const latest = Number(cause.details?.revision ?? revision.value);
        conflict.value = latest;
        status.value = '保存冲突';
        error.value = `文档已被他人修改（服务端 v${latest}）。请重新加载或先复制本地内容。`;
      } else {
        status.value = '保存失败';
        error.value = cause instanceof ApiError ? cause.message : '保存失败，请稍后重试';
      }
    } finally {
      saving.value = false;
    }
  }

  async function reload() {
    if (dirty.value && !window.confirm('重新加载会丢弃本地未保存内容，确定继续吗？')) return;
    await load();
  }

  async function uploadMedia(event: Event, purpose: 'doc-image' | 'doc-file') {
    const input = event.target as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    uploading.value = true;
    error.value = '';
    try {
      const form = new FormData();
      form.append('purpose', purpose);
      form.append('doc_id', docId.value);
      form.append('file', file);
      const media = await mediaApi.upload(form);
      const url = `${apiOrigin()}${media.url}`;
      const markdown =
        purpose === 'doc-image' && file.type.startsWith('image/')
          ? `\n\n![${file.name}](${url})\n`
          : `\n\n[${file.name}](${url})\n`;
      content.value = `${content.value}${markdown}`;
      dirty.value = true;
      writeDraft(content.value);
      status.value = '媒体已上传，请保存';
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '上传失败';
    } finally {
      uploading.value = false;
      input.value = '';
    }
  }

  async function shareDocument() {
    shareBusy.value = true;
    error.value = '';
    try {
      const link = await documentApi.share(docId.value);
      const url = `${window.location.origin}/share/d/${link.token}`;
      shareUrl.value = url;
      await navigator.clipboard?.writeText(url).catch(() => undefined);
      status.value = '分享链接已复制';
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '创建分享链接失败';
    } finally {
      shareBusy.value = false;
    }
  }

  async function renameDocument() {
    if (!meta.value || !titleDraft.value.trim() || titleDraft.value === meta.value.title) return;
    try {
      meta.value = await documentApi.update(docId.value, { title: titleDraft.value.trim() });
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '重命名失败';
    }
  }

  async function renameFromMenu() {
    const title = window.prompt('重命名文档', meta.value?.title ?? '');
    if (!title?.trim()) return;
    try {
      meta.value = await documentApi.update(docId.value, { title: title.trim() });
      titleDraft.value = title.trim();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '重命名失败';
    }
  }

  function exportDocument() {
    const title = meta.value?.title || '未命名文档';
    const blob = new Blob([content.value], { type: 'text/markdown;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = `${title.replace(/[\\/:*?"<>|]/g, '_')}.md`;
    link.click();
    URL.revokeObjectURL(url);
  }

  function openDocumentMenu(event: MouseEvent) {
    event.preventDefault();
    contextMenu.value = { x: event.clientX, y: event.clientY };
  }

  const documentMenuItems = computed(() => [
    { label: '重命名文档', icon: '✎', run: renameFromMenu },
    { label: '导出 Markdown', icon: '⇩', run: exportDocument },
    { label: '分享只读链接', icon: '↗', run: shareDocument },
    { label: '删除文档', icon: '×', danger: true, run: deleteDocument },
  ]);

  async function deleteDocument() {
    if (!meta.value || !window.confirm(`确定删除文档「${meta.value.title}」吗？将进入回收站。`))
      return;
    try {
      await documentApi.remove(docId.value);
      await navigateTo(`/spaces/${meta.value.space_id}`);
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '删除失败';
    }
  }

  async function loadVersions(page = versionPage.value) {
    try {
      const result = await documentApi.versions(docId.value, page, versionPageSize);
      versions.value = result.items;
      versionTotal.value = result.total;
      versionPage.value = Math.min(
        Math.max(page, 1),
        Math.max(1, Math.ceil(result.total / versionPageSize))
      );
    } catch {
      // 版本列表刷新失败不阻塞正文保存。
    }
  }

  function changeVersionPage(page: number) {
    if (page < 1 || page > versionPages.value) return;
    void loadVersions(page);
  }

  async function viewVersion(version: VersionMeta) {
    try {
      preview.value = await documentApi.version(docId.value, version.version);
      diffText.value = '';
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '读取版本失败';
    }
  }

  async function diffVersion(version: VersionMeta) {
    if (version.version <= 1) {
      error.value = '没有更早的版本可以对比';
      return;
    }
    try {
      const result = await documentApi.diff(docId.value, version.version, version.version - 1);
      preview.value = null;
      diffText.value = result.diff;
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '生成 diff 失败';
    }
  }

  async function rollback(version: VersionMeta) {
    if (
      !window.confirm(
        `回滚到 ${new Date(version.saved_at).toLocaleString()} 的历史内容？当前内容会保存为一个新版本。`
      )
    )
      return;
    try {
      const result = await documentApi.rollback(docId.value, version.version);
      content.value = result.content;
      savedContent.value = result.content;
      revision.value = result.revision;
      dirty.value = false;
      preview.value = null;
      diffText.value = '';
      status.value = '已回滚';
      await loadVersions();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '回滚失败';
    }
  }

  async function loadComments() {
    try {
      comments.value = await commentApi.list(docId.value);
    } catch {
      // 评论加载失败不影响正文。
    }
  }

  async function addComment() {
    commentError.value = '';
    if (!commentBody.value.trim()) return;
    const length = [...content.value].length;
    if (anchorStart.value < 0 || anchorEnd.value <= anchorStart.value || anchorEnd.value > length) {
      commentError.value = '锚点范围不合法';
      return;
    }
    try {
      await commentApi.create(docId.value, {
        anchor: { type: 'text', start: anchorStart.value, end: anchorEnd.value },
        body: commentBody.value.trim(),
      });
      commentBody.value = '';
      await loadComments();
    } catch (cause) {
      commentError.value = cause instanceof ApiError ? cause.message : '发表评论失败';
    }
  }

  async function reply(comment: Comment) {
    const body = window.prompt('回复内容');
    if (!body?.trim()) return;
    try {
      await commentApi.reply(comment.id, body.trim());
      await loadComments();
    } catch (cause) {
      commentError.value = cause instanceof ApiError ? cause.message : '回复失败';
    }
  }

  async function resolveComment(comment: Comment) {
    try {
      await commentApi.resolve(comment.id);
      await loadComments();
    } catch (cause) {
      commentError.value = cause instanceof ApiError ? cause.message : '操作失败';
    }
  }

  async function removeComment(comment: Comment) {
    if (!window.confirm('删除这条评论？')) return;
    try {
      await commentApi.remove(comment.id);
      await loadComments();
    } catch (cause) {
      commentError.value = cause instanceof ApiError ? cause.message : '删除评论失败';
    }
  }

  watch(docId, () => {
    void load();
  });

  onMounted(async () => {
    await load();
    autosaveTimer = setInterval(() => void saveNow(false), 5000);
  });

  onUnmounted(() => {
    if (autosaveTimer) clearInterval(autosaveTimer);
  });
</script>

<template>
  <section class="doc-page" @contextmenu.prevent="openDocumentMenu">
    <header class="doc-head">
      <input
        v-model="titleDraft"
        class="title-input"
        maxlength="255"
        aria-label="文档标题"
        :disabled="!meta"
        @blur="renameDocument"
      />
      <div class="head-actions">
        <span class="save-status">{{ status || (dirty ? '有未保存修改' : '已保存') }}</span>
        <button
          type="button"
          class="btn btn-secondary btn-sm"
          :disabled="shareBusy"
          @click="shareDocument"
        >
          {{ shareBusy ? '生成中…' : '分享' }}
        </button>
        <label class="btn btn-secondary btn-sm upload" :class="{ disabled: uploading }">
          {{ uploading ? '上传中…' : '上传图片' }}
          <input
            type="file"
            accept="image/*"
            hidden
            :disabled="uploading"
            @change="uploadMedia($event, 'doc-image')"
          />
        </label>
        <label class="btn btn-secondary btn-sm upload" :class="{ disabled: uploading }">
          上传附件
          <input
            type="file"
            accept=".pdf,.zip,.txt,.md,.doc,.docx,.xls,.xlsx,.ppt,.pptx"
            hidden
            :disabled="uploading"
            @change="uploadMedia($event, 'doc-file')"
          />
        </label>
        <button
          type="button"
          class="btn btn-primary btn-sm"
          :disabled="saving"
          @click="saveNow(true)"
        >
          {{ saving ? '保存中…' : '保存版本' }}
        </button>
        <button v-if="meta" type="button" class="btn btn-danger btn-sm" @click="deleteDocument">
          删除
        </button>
      </div>
    </header>

    <p v-if="error" class="alert">{{ error }}</p>
    <p v-if="shareUrl" class="share-line">
      只读分享链接：<a :href="shareUrl" target="_blank" rel="noreferrer">{{ shareUrl }}</a>
    </p>
    <div v-if="draftAvailable" class="draft-banner">
      <span>检测到本地未保存草稿（可能是上次网络中断留下的）。</span>
      <div>
        <button type="button" @click="restoreDraft">恢复草稿</button>
        <button type="button" class="text-button" @click="clearDraft">丢弃</button>
      </div>
    </div>
    <div v-if="conflict" class="conflict">
      <span>检测到版本冲突，服务端最新版本为 v{{ conflict }}。</span>
      <button type="button" @click="reload">重新加载</button>
    </div>

    <div class="doc-layout">
      <main class="editor-panel">
        <div v-if="loading" class="loading">加载中…</div>
        <ClientOnly v-else>
          <MarkdownEditor
            :key="docId"
            v-model="content"
            :doc-id="docId"
            :user-name="auth.user?.name || '匿名成员'"
            @change="onChange"
          />
        </ClientOnly>
      </main>

      <aside class="side">
        <details class="panel version-panel">
          <summary>
            <span>版本历史</span>
            <small>{{ versionTotal }} 个快照 · 点击展开</small>
          </summary>
          <ul class="version-list">
            <li v-for="version in versions" :key="version.version">
              <div>
                <strong>{{ new Date(version.saved_at).toLocaleString() }}</strong>
                <span>{{ version.saved_by.name }}</span>
                <small v-if="version.note">{{ version.note }}</small>
              </div>
              <div class="version-actions">
                <button type="button" @click="viewVersion(version)">查看</button>
                <button type="button" @click="diffVersion(version)">对比</button>
                <button type="button" class="link-danger" @click="rollback(version)">回滚</button>
              </div>
            </li>
          </ul>
          <p v-if="versions.length === 0" class="muted">还没有版本，点击「保存版本」生成快照。</p>
          <div v-if="versionTotal > versionPageSize" class="version-pager">
            <button
              type="button"
              :disabled="versionPage <= 1"
              @click="changeVersionPage(versionPage - 1)"
            >
              上一页
            </button>
            <span>{{ versionPage }} / {{ versionPages }}</span>
            <button
              type="button"
              :disabled="versionPage >= versionPages"
              @click="changeVersionPage(versionPage + 1)"
            >
              下一页
            </button>
          </div>
        </details>

        <section v-if="preview" class="panel">
          <div class="panel-head">
            <h2>{{ new Date(preview.updated_at).toLocaleString() }}</h2>
            <button type="button" class="text-button" @click="preview = null">关闭</button>
          </div>
          <pre class="preview">{{ preview.content }}</pre>
        </section>

        <section v-if="diffText" class="panel">
          <div class="panel-head">
            <h2>版本对比</h2>
            <button type="button" class="text-button" @click="diffText = ''">关闭</button>
          </div>
          <pre class="diff">{{ diffText }}</pre>
        </section>

        <section class="panel page-permission">
          <div class="panel-head">
            <h2>页面权限</h2>
            <span class="badge">{{ spaceRole || '继承空间' }}</span>
          </div>
          <p>此文档继承所属空间角色：EDITOR 及以上可编辑，VIEWER 只读；公开分享链接始终只读。</p>
          <NuxtLink class="permission-link" :to="`/spaces/${meta?.space_id}#permissions`"
            >查看空间成员与权限 →</NuxtLink
          >
        </section>

        <section class="panel">
          <div class="panel-head">
            <h2>评论</h2>
            <span>{{ comments.length }} 条</span>
          </div>
          <form class="comment-form" @submit.prevent="addComment">
            <textarea v-model="commentBody" rows="2" maxlength="10000" placeholder="写下评论…" />
            <div class="anchor-row">
              <label>锚点 <input v-model.number="anchorStart" type="number" min="0" /></label>
              <span>–</span>
              <label><input v-model.number="anchorEnd" type="number" min="1" /></label>
            </div>
            <p v-if="commentError" class="comment-error">{{ commentError }}</p>
            <button type="submit">发表评论</button>
          </form>
          <ul class="comment-list">
            <li
              v-for="comment in comments"
              :key="comment.id"
              :class="{ resolved: comment.resolved }"
            >
              <div class="comment-head">
                <strong>{{ comment.author.name }}</strong>
                <span v-if="comment.anchor"
                  >字符 {{ comment.anchor.start }}–{{ comment.anchor.end }}</span
                >
              </div>
              <p>{{ comment.body }}</p>
              <div class="comment-actions">
                <button type="button" @click="reply(comment)">回复</button>
                <button type="button" @click="resolveComment(comment)">
                  {{ comment.resolved ? '已解决' : '标记解决' }}
                </button>
                <button type="button" class="link-danger" @click="removeComment(comment)">
                  删除
                </button>
              </div>
              <ul v-if="comment.replies.length" class="replies">
                <li v-for="child in comment.replies" :key="child.id">
                  <strong>{{ child.author.name }}</strong>
                  <p>{{ child.body }}</p>
                </li>
              </ul>
            </li>
          </ul>
        </section>
      </aside>
    </div>
    <ContextMenu
      v-if="contextMenu"
      :x="contextMenu.x"
      :y="contextMenu.y"
      :items="documentMenuItems"
      @close="contextMenu = null"
    />
  </section>
</template>

<style scoped>
  .doc-page {
    max-width: 88rem;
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
  .doc-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    margin-bottom: 1.4rem;
  }
  .title-input {
    flex: 1;
    min-width: 16rem;
    padding: 0.35rem 0.5rem;
    border: 1px solid transparent;
    border-radius: 0.6rem;
    background: transparent;
    color: #171b25;
    font: inherit;
    font-size: clamp(1.8rem, 3.6vw, 2.6rem);
    font-weight: 700;
    letter-spacing: -0.05em;
  }
  .title-input:hover,
  .title-input:focus {
    border-color: #e5e7eb;
    background: #fff;
    outline: none;
  }
  .head-actions {
    display: flex;
    align-items: center;
    gap: 0.6rem;
  }
  .save-status {
    color: #6b7280;
    font-size: 0.8rem;
  }
  .comment-form button {
    padding: 0.6rem 0.85rem;
    border: 0;
    border-radius: 0.7rem;
    background: var(--accent);
    color: #fff;
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .alert {
    padding: 0.8rem 1rem;
    border-radius: 0.8rem;
    background: #fff1ec;
    color: #b43c1f;
  }
  .conflict {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.8rem;
    padding: 0.8rem 1rem;
    margin-bottom: 1rem;
    border-radius: 0.8rem;
    background: #fffbeb;
    color: #92400e;
  }
  .conflict button {
    border: 0;
    background: none;
    color: #92400e;
    font: inherit;
    font-weight: 700;
    text-decoration: underline;
    cursor: pointer;
  }
  .doc-layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 22rem;
    gap: 1.5rem;
    align-items: start;
  }
  .editor-panel,
  .panel {
    padding: 1.4rem;
    border: 1px solid rgb(23 27 37 / 8%);
    border-radius: 1.2rem;
    background: #fff;
  }
  .editor-panel {
    min-height: 30rem;
  }
  .side {
    display: grid;
    gap: 1rem;
  }
  .panel-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    margin-bottom: 0.9rem;
  }
  .panel-head h2 {
    margin: 0;
    font-size: 1rem;
  }
  .panel-head span {
    color: #9ca3af;
    font-size: 0.75rem;
  }
  .version-panel[open] .version-list {
    max-height: 340px;
    overflow-y: auto;
    padding-right: 0.35rem;
    scrollbar-width: thin;
    scrollbar-color: #d8d2c8 transparent;
  }
  .version-panel[open] .version-list::-webkit-scrollbar {
    width: 6px;
  }
  .version-panel[open] .version-list::-webkit-scrollbar-thumb {
    border-radius: 999px;
    background: #d8d2c8;
  }
  .version-pager {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    padding-top: 0.75rem;
    margin-top: 0.5rem;
    border-top: 1px solid #f3f1ec;
    color: var(--muted-ink);
    font-size: 0.68rem;
  }
  .version-pager button {
    padding: 0.25rem 0.5rem;
    border: 1px solid #e7e3dc;
    border-radius: 5px;
    background: #fff;
    color: var(--ink-soft);
    font: inherit;
    font-size: 0.68rem;
    cursor: pointer;
  }
  .version-pager button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .version-list {
    display: grid;
    gap: 0.7rem;
    padding: 0;
    margin: 0;
    list-style: none;
  }
  .version-list li {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 0.6rem;
    padding-bottom: 0.6rem;
    border-bottom: 1px solid #f3f4f6;
  }
  .version-list strong {
    display: block;
    font-size: 0.85rem;
  }
  .version-list span,
  .version-list small {
    display: block;
    color: #9ca3af;
    font-size: 0.7rem;
  }
  .version-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
  }
  .version-actions button,
  .comment-actions button,
  .text-button {
    padding: 0.15rem 0.3rem;
    border: 0;
    background: none;
    color: #6b7280;
    font: inherit;
    font-size: 0.72rem;
    cursor: pointer;
  }
  .link-danger {
    color: #b91c1c !important;
  }
  .preview,
  .diff {
    max-height: 22rem;
    padding: 0.8rem;
    overflow: auto;
    border-radius: 0.7rem;
    background: #f9fafb;
    font-size: 0.75rem;
    white-space: pre-wrap;
  }
  .diff {
    background: #171b25;
    color: #e5e7eb;
  }
  .muted {
    margin: 0;
    color: #9ca3af;
    font-size: 0.8rem;
  }
  .comment-form {
    display: grid;
    gap: 0.5rem;
    margin-bottom: 1rem;
  }
  .comment-form textarea,
  .comment-form input {
    width: 100%;
    padding: 0.5rem 0.6rem;
    border: 1px solid #e5e7eb;
    border-radius: 0.6rem;
    font: inherit;
  }
  .anchor-row {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    color: #6b7280;
    font-size: 0.75rem;
  }
  .anchor-row label {
    display: flex;
    align-items: center;
    gap: 0.3rem;
  }
  .anchor-row input {
    width: 4rem;
  }
  .comment-form button {
    background: #e86f4f;
    color: #fff;
  }
  .comment-error {
    margin: 0;
    color: #b91c1c;
    font-size: 0.75rem;
  }
  .comment-list {
    display: grid;
    gap: 1rem;
    padding: 0;
    margin: 0;
    list-style: none;
  }
  .comment-list > li {
    padding-bottom: 0.8rem;
    border-bottom: 1px solid #f3f4f6;
  }
  .comment-list > li.resolved {
    opacity: 0.6;
  }
  .comment-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
  }
  .comment-head strong {
    font-size: 0.82rem;
  }
  .comment-head span {
    color: #9ca3af;
    font-size: 0.68rem;
  }
  .comment-list p {
    margin: 0.35rem 0;
    color: #374151;
    font-size: 0.82rem;
    white-space: pre-wrap;
  }
  .comment-actions {
    display: flex;
    gap: 0.4rem;
  }
  .replies {
    display: grid;
    gap: 0.4rem;
    padding: 0.5rem 0 0 0.8rem;
    margin: 0.4rem 0 0;
    border-left: 2px solid #f3f4f6;
    list-style: none;
  }
  .replies strong {
    font-size: 0.75rem;
  }
  .loading {
    padding: 4rem;
    color: #9ca3af;
    text-align: center;
  }
  @media (max-width: 1000px) {
    .doc-layout {
      grid-template-columns: 1fr;
    }
  }
</style>
