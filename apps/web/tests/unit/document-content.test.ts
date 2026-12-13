import { effectScope } from 'vue';
import { afterEach, expect, it, vi } from 'vitest';
import { useDocumentContent } from '../../app/composables/use-document-content';

const source = [
  '```sh',
  'echo "$HOME" | grep "\\|\\$\\_"',
  '```',
  '$x_1 + y$<br>',
  '| Word | 内容 |',
  '| --- | --- |',
  '| a\\|b | 行一<br />行二 |',
  '',
].join('\n');

function setup() {
  const storage = new Map<string, string>();
  vi.stubGlobal('window', {
    localStorage: {
      getItem: (key: string) => storage.get(key),
      setItem: (key: string, value: string) => storage.set(key, value),
      removeItem: (key: string) => storage.delete(key),
    },
  });
  const request = vi.fn(async (url: string, init: RequestInit) => {
    if (url.includes('/rollback') && init.method === 'POST') {
      return Response.json({ content: '历史版本内容', revision: 9 });
    }
    if (init.method === 'POST') return Response.json({ revision: 4 });
    if (url.endsWith('/content')) return Response.json({ content: source, revision: 3 });
    if (url.includes('/versions')) return Response.json({ items: [], total: 0 });
    if (url.includes('/comments')) return Response.json([]);
    return Response.json({ id: 'a' });
  });
  vi.stubGlobal('fetch', request);
  return { ...useDocumentContent('a'), request, storage };
}

afterEach(() => vi.unstubAllGlobals());

it('打开并手动保存时逐字保留 Markdown 和 Word 表格', async () => {
  const doc = setup();
  await doc.load();
  expect(doc.content.value).toBe(source);
  await doc.saveNow(true);
  const post = doc.request.mock.calls.find(([, init]) => init.method === 'POST');
  expect(JSON.parse(String(post?.[1].body)).content).toBe(source);
});

it('评论和版本失败仍可编辑正文', async () => {
  const doc = setup();
  const respond = doc.request.getMockImplementation()!;
  doc.request.mockImplementation(async (url, init) => {
    if (/comments|versions/.test(url)) throw new Error('offline');
    return respond(url, init);
  });
  await doc.load();
  expect(doc.content.value).toBe(source);
  doc.onChange('编辑');
  await doc.saveNow(false);
  expect(doc.revision.value).toBe(4);
});

it('加载中或失败时禁止编辑和保存，重试成功后才开放', async () => {
  const doc = setup();
  doc.request.mockRejectedValueOnce(new Error('offline'));
  const loading = doc.load();
  doc.onChange('空白');
  await doc.saveNow(true);
  await loading;
  doc.onChange('空白');
  await doc.saveNow(false);
  expect(doc.request.mock.calls.some(([, init]) => init.method === 'POST')).toBe(false);
  expect(doc.content.value).toBe('');
  await doc.load();
  expect(doc.content.value).toBe(source);
});

it('在途输入只确认提交快照，下一次保存才清草稿', async () => {
  const doc = setup();
  await doc.load();
  doc.onChange('提交');
  const saving = doc.saveNow(false);
  doc.onChange('继续输入');
  await saving;
  expect(doc.savedContent.value).toBe('提交');
  expect(doc.dirty.value).toBe(true);
  expect(JSON.parse(String(doc.storage.get('kb.draft.a'))).content).toBe('继续输入');
  await doc.saveNow(true);
  expect(doc.dirty.value).toBe(false);
  expect(doc.storage.size).toBe(0);
  const posts = doc.request.mock.calls.filter(([, init]) => init.method === 'POST');
  expect(posts.map(([, init]) => JSON.parse(String(init.body)))).toEqual([
    { content: '提交', create_version: false, base_rev: 3 },
    { content: '继续输入', create_version: true, base_rev: 4 },
  ]);
});

it('409 保留本地编辑、草稿和原基线，提示最新版本并暂停自动重试', async () => {
  const doc = setup();
  await doc.load();
  doc.onChange('本地');
  doc.request.mockResolvedValueOnce(
    Response.json({ error: { code: 'CONFLICT', details: { revision: 8 } } }, { status: 409 })
  );
  await doc.saveNow(true);
  await doc.saveNow(false);
  expect(doc.conflict.value).toBe(8);
  expect(doc.revision.value).toBe(3);
  expect(doc.content.value).toBe('本地');
  expect(doc.dirty.value).toBe(true);
  expect(JSON.parse(String(doc.storage.get('kb.draft.a'))).content).toBe('本地');
});

it('离开文档后旧保存响应不能清除再次进入时的新草稿', async () => {
  const scope = effectScope();
  const doc = scope.run(setup)!;
  await doc.load();
  doc.onChange('旧编辑');
  const saving = doc.saveNow(true);
  scope.stop();
  const next = useDocumentContent('a');
  next.writeDraft('新编辑');
  await saving;
  expect(JSON.parse(String(doc.storage.get('kb.draft.a'))).content).toBe('新编辑');
});

it('检测到不同本地草稿时提示恢复，restoreDraft 恢复后不再重复覆盖', async () => {
  const doc = setup();
  doc.storage.set('kb.draft.a', JSON.stringify({ content: '本地未保存草稿', at: Date.now() }));
  await doc.load();
  expect(doc.draftAvailable.value).toBe(true);
  expect(doc.status.value).toBe('发现本地草稿');
  expect(doc.content.value).toBe(source);

  doc.restoreDraft();
  expect(doc.content.value).toBe('本地未保存草稿');
  expect(doc.dirty.value).toBe(true);
  expect(doc.draftAvailable.value).toBe(false);
  expect(doc.status.value).toBe('已恢复本地草稿');

  // 重复调用不能把已恢复内容覆盖成空串。
  doc.restoreDraft();
  expect(doc.content.value).toBe('本地未保存草稿');
});

it('存在草稿横幅时继续输入会自动关闭横幅并覆盖本地草稿', async () => {
  const doc = setup();
  doc.storage.set('kb.draft.a', JSON.stringify({ content: '旧草稿', at: Date.now() }));
  await doc.load();
  expect(doc.draftAvailable.value).toBe(true);

  doc.onChange('新输入内容');
  expect(doc.draftAvailable.value).toBe(false);
  expect(doc.content.value).toBe('新输入内容');
  expect(doc.dirty.value).toBe(true);
  expect(JSON.parse(String(doc.storage.get('kb.draft.a'))).content).toBe('新输入内容');
});

it('冲突后重新加载失败保留草稿，成功后清理旧草稿并清除发现草稿状态', async () => {
  const doc = setup();
  await doc.load();
  doc.onChange('本地编辑');
  doc.request.mockResolvedValueOnce(
    Response.json({ error: { code: 'CONFLICT', details: { revision: 8 } } }, { status: 409 })
  );
  await doc.saveNow(true);
  expect(doc.conflict.value).toBe(8);

  // 重载失败（如断网）绝不误删本地草稿。
  doc.request.mockRejectedValueOnce(new Error('offline'));
  await doc.load({ discardDraft: true });
  expect(doc.contentLoaded.value).toBe(false);
  expect(JSON.parse(String(doc.storage.get('kb.draft.a'))).content).toBe('本地编辑');

  // 重载成功后更新到服务端最新内容，同时清掉旧草稿与状态文案。
  const respond = doc.request.getMockImplementation()!;
  doc.request.mockImplementation(async (url, init) => {
    if (url.endsWith('/content') && init.method !== 'POST') {
      return Response.json({ content: '他人新提交', revision: 8 });
    }
    return respond(url, init);
  });
  await doc.load({ discardDraft: true });
  expect(doc.contentLoaded.value).toBe(true);
  expect(doc.content.value).toBe('他人新提交');
  expect(doc.revision.value).toBe(8);
  expect(doc.conflict.value).toBeNull();
  expect(doc.dirty.value).toBe(false);
  expect(doc.draftAvailable.value).toBe(false);
  expect(doc.status.value).toBe('');
  expect(doc.storage.has('kb.draft.a')).toBe(false);
});

it('回滚受未加载与保存中守卫保护，成功后清除冲突/错误/草稿并恢复自动保存', async () => {
  const doc = setup();
  // 未加载完成时守卫拦截回滚。
  expect(await doc.rollbackVersion(1)).toBe(false);
  expect(doc.request).not.toHaveBeenCalled();

  await doc.load();
  doc.onChange('冲突前本地修改');

  // 保存进行中时守卫拦截回滚。
  let resolveSave!: (res: Response) => void;
  doc.request.mockImplementationOnce(
    () =>
      new Promise<Response>((resolve) => {
        resolveSave = resolve;
      })
  );
  const inFlightSave = doc.saveNow(true);
  expect(doc.saving.value).toBe(true);
  expect(await doc.rollbackVersion(1)).toBe(false);
  expect(doc.request.mock.calls.some(([url]) => String(url).includes('/rollback'))).toBe(false);

  // 保存返回 409 冲突后执行回滚，应清空 conflict / error / 本地草稿。
  resolveSave(
    Response.json({ error: { code: 'CONFLICT', details: { revision: 8 } } }, { status: 409 })
  );
  await inFlightSave;
  expect(doc.conflict.value).toBe(8);
  expect(doc.error.value).not.toBe('');
  expect(doc.storage.has('kb.draft.a')).toBe(true);

  expect(await doc.rollbackVersion(1)).toBe(true);
  expect(doc.content.value).toBe('历史版本内容');
  expect(doc.savedContent.value).toBe('历史版本内容');
  expect(doc.revision.value).toBe(9);
  expect(doc.dirty.value).toBe(false);
  expect(doc.conflict.value).toBeNull();
  expect(doc.error.value).toBe('');
  expect(doc.status.value).toBe('已回滚');
  expect(doc.draftAvailable.value).toBe(false);
  expect(doc.storage.has('kb.draft.a')).toBe(false);

  // 回滚后后续自动保存不再被旧 conflict 阻塞，且携带新基线 revision = 9。
  doc.onChange('回滚后继续编辑');
  await doc.saveNow(false);
  const autosave = doc.request.mock.calls.find(
    ([url, init]) =>
      String(url).endsWith('/content') &&
      init.method === 'POST' &&
      JSON.parse(String(init.body)).base_rev === 9
  );
  expect(autosave).toBeDefined();
  expect(JSON.parse(String(autosave?.[1].body))).toEqual({
    content: '回滚后继续编辑',
    create_version: false,
    base_rev: 9,
  });
});
