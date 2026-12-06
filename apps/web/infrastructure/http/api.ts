// 业务 API：一个模块一组函数，页面与 store 不直接拼 URL。

import type {
  AuthResponse,
  AdminUser,
  AuditLog,
  Comment,
  GroupPermission,
  SpaceGroupGrant,
  UserGroup,
  UserGroupDetail,
  CreatedUser,
  DiffResult,
  DocumentContent,
  DocumentMeta,
  MediaMeta,
  ImportUsersResult,
  PageResult,
  PublicDocument,
  PublicSpace,
  PublicSpaceSummary,
  SearchHit,
  ShareLink,
  SiteSettings,
  Space,
  SpaceMember,
  User,
  UserBrief,
  VersionMeta,
} from '~/types/api';
import { apiFetch } from './client';

export const authApi = {
  register: (input: { email: string; password: string; name: string }) =>
    apiFetch<AuthResponse>('/auth/register', { method: 'POST', body: input, auth: false }),
  login: (input: { email: string; password: string }) =>
    apiFetch<AuthResponse>('/auth/login', { method: 'POST', body: input, auth: false }),
  login2fa: (input: { challenge_id: string; code: string }) =>
    apiFetch<AuthResponse>('/auth/login/2fa', { method: 'POST', body: input, auth: false }),
  logout: () => apiFetch<undefined>('/auth/logout', { method: 'POST' }),
  me: () => apiFetch<User>('/auth/me'),
  changePassword: (input: { old_password: string; new_password: string }) =>
    apiFetch<undefined>('/auth/password', { method: 'POST', body: input }),
  totpSetup: (secret?: string) =>
    apiFetch<{ secret: string; otpauth_url: string }>('/auth/totp/setup', {
      method: 'POST',
      body: secret ? { secret } : {},
    }),
  totpEnable: (code: string) =>
    apiFetch<undefined>('/auth/totp/enable', { method: 'POST', body: { code } }),
  totpDisable: (code: string) =>
    apiFetch<undefined>('/auth/totp/disable', { method: 'POST', body: { code } }),
};

export const usersApi = {
  get: (id: string) => apiFetch<User>(`/users/${id}`),
  updateMe: (input: { name?: string; avatar_url?: string }) =>
    apiFetch<User>('/users/me', { method: 'PATCH', body: input }),
  search: (q: string) => apiFetch<UserBrief[]>(`/users/search?q=${encodeURIComponent(q)}`),
};

export const spaceApi = {
  list: (page = 1, pageSize = 20) =>
    apiFetch<PageResult<Space>>(`/spaces?page=${page}&page_size=${pageSize}`),
  create: (input: { name: string; description?: string }) =>
    apiFetch<Space>('/spaces', { method: 'POST', body: input }),
  get: (id: string) => apiFetch<Space>(`/spaces/${id}`),
  update: (id: string, input: { name?: string; description?: string }) =>
    apiFetch<Space>(`/spaces/${id}`, { method: 'PATCH', body: input }),
  share: (id: string) => apiFetch<ShareLink>(`/spaces/${id}/share`, { method: 'POST' }),
  setPublic: (id: string, input: { public: boolean; slug?: string }) =>
    apiFetch<import('~/types/api').SpacePublic>(`/spaces/${id}/public`, {
      method: 'PUT',
      body: input,
    }),
  unshare: (id: string) => apiFetch<undefined>(`/spaces/${id}/share`, { method: 'DELETE' }),
  remove: (id: string) => apiFetch<undefined>(`/spaces/${id}`, { method: 'DELETE' }),
  members: (id: string, page = 1, pageSize = 50) =>
    apiFetch<PageResult<SpaceMember>>(`/spaces/${id}/members?page=${page}&page_size=${pageSize}`),
  addMember: (id: string, input: { user_id: string; role: string }) =>
    apiFetch<SpaceMember>(`/spaces/${id}/members`, { method: 'POST', body: input }),
  updateMember: (id: string, userId: string, role: string) =>
    apiFetch<SpaceMember>(`/spaces/${id}/members/${userId}`, { method: 'PATCH', body: { role } }),
  removeMember: (id: string, userId: string) =>
    apiFetch<undefined>(`/spaces/${id}/members/${userId}`, { method: 'DELETE' }),
  groupGrants: (id: string) => apiFetch<SpaceGroupGrant[]>(`/spaces/${id}/group-grants`),
  grantGroup: (id: string, input: { group_id: string; permission: GroupPermission }) =>
    apiFetch<SpaceGroupGrant>(`/spaces/${id}/group-grants`, { method: 'POST', body: input }),
  revokeGroupGrant: (id: string, groupId: string) =>
    apiFetch<undefined>(`/spaces/${id}/group-grants/${groupId}`, { method: 'DELETE' }),
  documents: (id: string, page = 1, pageSize = 50, keyword = '') =>
    apiFetch<PageResult<DocumentMeta>>(
      `/spaces/${id}/documents?page=${page}&page_size=${pageSize}${
        keyword ? `&keyword=${encodeURIComponent(keyword)}` : ''
      }`
    ),
  createDocument: (id: string, input: { title: string; format?: string; parent_id?: string }) =>
    apiFetch<DocumentMeta>(`/spaces/${id}/documents`, { method: 'POST', body: input }),
  trash: (id: string, page = 1, pageSize = 20) =>
    apiFetch<PageResult<DocumentMeta>>(`/spaces/${id}/trash?page=${page}&page_size=${pageSize}`),
  audit: (id: string, page = 1, pageSize = 50) =>
    apiFetch<PageResult<AuditLog>>(`/spaces/${id}/audit?page=${page}&page_size=${pageSize}`),
};

export const documentApi = {
  get: (id: string) => apiFetch<DocumentMeta>(`/documents/${id}`),
  update: (id: string, input: { title?: string; parent_id?: string | null; sort_order?: number }) =>
    apiFetch<DocumentMeta>(`/documents/${id}`, { method: 'PATCH', body: input }),
  share: (id: string) => apiFetch<ShareLink>(`/documents/${id}/share`, { method: 'POST' }),
  unshare: (id: string) => apiFetch<undefined>(`/documents/${id}/share`, { method: 'DELETE' }),
  remove: (id: string) => apiFetch<undefined>(`/documents/${id}`, { method: 'DELETE' }),
  restore: (id: string) => apiFetch<DocumentMeta>(`/documents/${id}/restore`, { method: 'POST' }),
  content: (id: string) => apiFetch<DocumentContent>(`/documents/${id}/content`),
  putContent: (id: string, content: string, createVersion = true) =>
    apiFetch<DocumentContent>(`/documents/${id}/content`, {
      method: 'POST',
      body: { content, create_version: createVersion },
    }),
  patchContent: (
    id: string,
    baseRev: number,
    content: string,
    previousContent: string,
    createVersion = true
  ) =>
    apiFetch<{ revision: number }>(`/documents/${id}/content`, {
      method: 'PATCH',
      body: {
        base_rev: baseRev,
        create_version: createVersion,
        ops: [
          {
            type: 'replace',
            start: 0,
            end: [...previousContent].length,
            text: content,
          },
        ],
      },
    }),
  versions: (id: string, page = 1, pageSize = 20) =>
    apiFetch<PageResult<VersionMeta>>(
      `/documents/${id}/versions?page=${page}&page_size=${pageSize}`
    ),
  version: (id: string, version: number) =>
    apiFetch<DocumentContent>(`/documents/${id}/versions/${version}`),
  diff: (id: string, target: number, base: number) =>
    apiFetch<DiffResult>(`/documents/${id}/versions/${target}/diff?base=${base}`),
  rollback: (id: string, version: number) =>
    apiFetch<DocumentContent>(`/documents/${id}/versions/${version}/rollback`, { method: 'POST' }),
};

export const commentApi = {
  list: (docId: string, resolved?: boolean) =>
    apiFetch<Comment[]>(
      `/documents/${docId}/comments${resolved === undefined ? '' : `?resolved=${resolved}`}`
    ),
  create: (
    docId: string,
    input: { anchor: { type: 'text'; start: number; end: number }; body: string }
  ) => apiFetch<Comment>(`/documents/${docId}/comments`, { method: 'POST', body: input }),
  reply: (commentId: string, body: string) =>
    apiFetch<Comment>(`/comments/${commentId}/replies`, { method: 'POST', body: { body } }),
  resolve: (commentId: string) =>
    apiFetch<Comment>(`/comments/${commentId}/resolve`, { method: 'POST' }),
  remove: (commentId: string) =>
    apiFetch<undefined>(`/comments/${commentId}`, { method: 'DELETE' }),
};

export const shareApi = {
  publicSpaces: (page = 1, pageSize = 12) =>
    apiFetch<PageResult<PublicSpaceSummary>>(`/public/spaces?page=${page}&page_size=${pageSize}`, {
      auth: false,
    }),
  document: (token: string) =>
    apiFetch<PublicDocument>(`/public/documents/${token}`, { auth: false }),
  space: (token: string) => apiFetch<PublicSpace>(`/public/spaces/${token}`, { auth: false }),
  spaceDocument: (token: string, docId: string) =>
    apiFetch<PublicDocument>(`/public/spaces/${token}/documents/${docId}`, { auth: false }),
};

export const groupApi = {
  list: () => apiFetch<UserGroup[]>('/admin/groups'),
  detail: (id: string) => apiFetch<UserGroupDetail>(`/admin/groups/${id}`),
  create: (input: { name: string; description?: string }) =>
    apiFetch<UserGroup>('/admin/groups', { method: 'POST', body: input }),
  update: (id: string, input: { name?: string; description?: string }) =>
    apiFetch<UserGroup>(`/admin/groups/${id}`, { method: 'PATCH', body: input }),
  remove: (id: string) => apiFetch<undefined>(`/admin/groups/${id}`, { method: 'DELETE' }),
  addMember: (id: string, userId: string) =>
    apiFetch<UserGroupDetail>(`/admin/groups/${id}/members`, {
      method: 'POST',
      body: { user_id: userId },
    }),
  removeMember: (id: string, userId: string) =>
    apiFetch<UserGroupDetail>(`/admin/groups/${id}/members/${userId}`, { method: 'DELETE' }),
};

export const adminApi = {
  users: (q = '', page = 1, pageSize = 50) =>
    apiFetch<PageResult<AdminUser>>(
      `/admin/users?page=${page}&page_size=${pageSize}${q ? `&q=${encodeURIComponent(q)}` : ''}`
    ),
  create: (input: { email: string; name: string; password?: string; is_site_admin?: boolean }) =>
    apiFetch<CreatedUser>('/admin/users', { method: 'POST', body: input }),
  update: (id: string, input: { name?: string; is_disabled?: boolean; is_site_admin?: boolean }) =>
    apiFetch<AdminUser>(`/admin/users/${id}`, { method: 'PATCH', body: input }),
  resetPassword: (id: string) =>
    apiFetch<{ password: string }>(`/admin/users/${id}/reset-password`, { method: 'POST' }),
  disableTotp: (id: string) =>
    apiFetch<AdminUser>(`/admin/users/${id}/totp/disable`, { method: 'POST' }),
  importExcel: (file: File) => {
    const form = new FormData();
    form.append('file', file);
    return apiFetch<ImportUsersResult>('/admin/users/import', { method: 'POST', body: form });
  },
};

export const siteApi = {
  get: () => apiFetch<SiteSettings>('/site', { auth: false }),
  update: (input: Partial<Omit<SiteSettings, 'updated_at'>>) =>
    apiFetch<SiteSettings>('/site', { method: 'PATCH', body: input }),
};

export const wsApi = {
  ticket: (docId: string) =>
    apiFetch<{ ticket: string; expires_in: number }>('/ws/ticket', {
      method: 'POST',
      body: { doc_id: docId },
    }),
};

export const mediaApi = {
  upload: (form: FormData) => apiFetch<MediaMeta>('/media', { method: 'POST', body: form }),
};

export const searchApi = {
  search: (q: string, spaceId?: string, page = 1, pageSize = 20) =>
    apiFetch<PageResult<SearchHit>>(
      `/search?q=${encodeURIComponent(q)}&page=${page}&page_size=${pageSize}${
        spaceId ? `&space_id=${spaceId}` : ''
      }`
    ),
};
