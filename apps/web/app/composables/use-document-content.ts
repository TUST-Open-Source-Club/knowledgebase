import { onScopeDispose, ref } from 'vue';
import { ApiError } from '../../infrastructure/http/client';
import { commentApi, documentApi } from '../../infrastructure/http/api';
import type { Comment, DocumentMeta, VersionMeta } from '../types/api';

export function useDocumentContent(id: string) {
  const meta = ref<DocumentMeta | null>(null);
  const content = ref('');
  const savedContent = ref('');
  const revision = ref(0);
  const dirty = ref(false);
  const saving = ref(false);
  const status = ref('');
  const error = ref('');
  const conflict = ref<number | null>(null);
  const loading = ref(true);
  const contentLoaded = ref(false);
  const versions = ref<VersionMeta[]>([]);
  const versionPage = ref(1);
  const versionPageSize = 10;
  const versionTotal = ref(0);
  const comments = ref<Comment[]>([]);
  const draftAvailable = ref(false);
  const draftContent = ref('');
  const draftKey = `kb.draft.${id}`;

  // 路由切换后，旧请求不能清掉同一文档再次打开时的新草稿。
  let disposed = false;
  onScopeDispose(() => {
    disposed = true;
    contentLoaded.value = false;
  }, true);

  async function load(options?: { discardDraft?: boolean }) {
    contentLoaded.value = false;
    meta.value = null;
    conflict.value = null;
    status.value = '';
    loading.value = true;
    error.value = '';
    try {
      const [metaResult, contentResult] = await Promise.all([
        documentApi.get(id),
        documentApi.content(id),
      ]);
      if (disposed) return;
      meta.value = metaResult;
      content.value = contentResult.content;
      savedContent.value = content.value;
      revision.value = contentResult.revision;
      contentLoaded.value = true;
      void loadVersions(1);
      void loadComments();
      dirty.value = false;
      if (options?.discardDraft) {
        // 用户确认重新加载并放弃本地未保存内容，重载成功后清旧草稿，避免旧草稿带着新 revision 覆盖他人提交。
        clearDraft();
        status.value = '';
      } else {
        const draft = readDraft();
        if (draft && draft.content !== contentResult.content) {
          draftAvailable.value = true;
          draftContent.value = draft.content;
          status.value = '发现本地草稿';
        } else {
          draftAvailable.value = false;
          draftContent.value = '';
        }
      }
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '加载文档失败';
    } finally {
      loading.value = false;
    }
  }

  function onChange(value: string) {
    if (disposed || !contentLoaded.value) return;
    content.value = value;
    dirty.value = value !== savedContent.value;
    draftAvailable.value = false;
    draftContent.value = '';
    status.value = dirty.value ? '有未保存修改' : '已保存';
    writeDraft(value);
  }

  function readDraft(): { content: string } | null {
    try {
      const raw = window.localStorage.getItem(draftKey);
      if (!raw) return null;
      const parsed = JSON.parse(raw) as { content?: string };
      return typeof parsed.content === 'string' ? { content: parsed.content } : null;
    } catch {
      return null;
    }
  }

  function writeDraft(value: string): void {
    try {
      window.localStorage.setItem(draftKey, JSON.stringify({ content: value, at: Date.now() }));
    } catch {
      // localStorage 不可用时忽略；服务端保存仍是主链路。
    }
  }

  function clearDraft(): void {
    try {
      window.localStorage.removeItem(draftKey);
    } catch {
      // 忽略。
    }
    draftAvailable.value = false;
    draftContent.value = '';
  }

  function restoreDraft(): void {
    if (!draftAvailable.value) return;
    content.value = draftContent.value;
    dirty.value = content.value !== savedContent.value;
    status.value = '已恢复本地草稿';
    draftAvailable.value = false;
    draftContent.value = '';
  }

  async function saveNow(manual = true) {
    if (disposed || !contentLoaded.value || saving.value) return;
    if (!manual && (!dirty.value || conflict.value !== null)) return;
    const submitted = content.value;
    const baseRev = revision.value;
    saving.value = true;
    status.value = manual ? '保存中…' : '自动保存中…';
    error.value = '';
    try {
      const result = await documentApi.putContent(id, submitted, manual, baseRev);
      if (disposed) return;
      revision.value = result.revision;
      savedContent.value = submitted;
      dirty.value = content.value !== submitted;
      conflict.value = null;
      if (dirty.value) {
        writeDraft(content.value);
        status.value = '有未保存修改';
      } else {
        clearDraft();
        status.value = manual ? '已保存版本' : '已自动保存';
      }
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

  async function rollbackVersion(version: number): Promise<boolean> {
    if (disposed || !contentLoaded.value || saving.value) return false;
    saving.value = true;
    error.value = '';
    try {
      const result = await documentApi.rollback(id, version);
      if (disposed) return false;
      content.value = result.content;
      savedContent.value = result.content;
      revision.value = result.revision;
      dirty.value = false;
      // 回滚产生新的服务端基线，清除冲突与旧草稿，避免后续自动保存继续被 conflict 拦截。
      conflict.value = null;
      error.value = '';
      clearDraft();
      status.value = '已回滚';
      await loadVersions();
      return true;
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '回滚失败';
      return false;
    } finally {
      saving.value = false;
    }
  }

  async function loadVersions(page = versionPage.value) {
    try {
      const result = await documentApi.versions(id, page, versionPageSize);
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

  async function loadComments() {
    try {
      comments.value = await commentApi.list(id);
    } catch {
      // 评论加载失败不影响正文。
    }
  }

  return {
    meta,
    content,
    savedContent,
    revision,
    dirty,
    saving,
    status,
    error,
    conflict,
    loading,
    contentLoaded,
    versions,
    versionPage,
    versionPageSize,
    versionTotal,
    comments,
    draftAvailable,
    load,
    onChange,
    writeDraft,
    clearDraft,
    restoreDraft,
    saveNow,
    rollbackVersion,
    loadVersions,
    loadComments,
  };
}
