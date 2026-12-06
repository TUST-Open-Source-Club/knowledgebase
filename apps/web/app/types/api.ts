// 与 docs/api.md 对齐的接口类型；字段名保持 snake_case。

export type SpaceRole = 'OWNER' | 'ADMIN' | 'EDITOR' | 'VIEWER';

export interface UserBrief {
  id: string;
  name: string;
  avatar_url: string;
}

export interface User extends UserBrief {
  email: string;
  totp_enabled: boolean;
  is_site_admin: boolean;
  created_at: string;
}

export interface AuthTokens {
  access_token: string;
  refresh_token: string;
  token_type: string;
  expires_in: number;
}

export interface AuthResponse extends AuthTokens {
  user: User;
}

export interface PageResult<T> {
  total: number;
  page: number;
  page_size: number;
  items: T[];
}

export interface Space {
  id: string;
  name: string;
  description: string;
  owner_id: string;
  my_role: SpaceRole;
  doc_count: number;
  is_public: boolean;
  public_slug: string | null;
  created_at: string;
  updated_at: string;
}

export interface SpaceMember {
  user: UserBrief;
  role: SpaceRole;
  joined_at: string;
}

export type GroupPermission = 'READ' | 'WRITE' | 'MANAGE';

export interface UserGroup {
  id: string;
  name: string;
  description: string;
  member_count: number;
  created_at: string;
}

export interface UserGroupMember {
  group_id: string;
  user: UserBrief;
  joined_at: string;
}

export interface UserGroupDetail {
  group: UserGroup;
  members: UserGroupMember[];
}

export interface SpaceGroupGrant {
  space_id: string;
  group: UserGroup;
  permission: GroupPermission;
  created_at: string;
}

export interface DocumentMeta {
  id: string;
  space_id: string;
  parent_id: string | null;
  title: string;
  format: 'markdown';
  revision: number;
  sort_order: number;
  created_by: UserBrief;
  updated_by: UserBrief;
  created_at: string;
  updated_at: string;
}

export interface DocumentContent {
  doc_id: string;
  revision: number;
  format: 'markdown';
  content: string;
  updated_by: UserBrief;
  updated_at: string;
}

export interface VersionMeta {
  version: number;
  title: string;
  saved_by: UserBrief;
  saved_at: string;
  note: string | null;
  size: number;
}

export interface DiffResult {
  base: number;
  target: number;
  format: 'unified';
  diff: string;
}

export interface CommentAnchor {
  type: 'text';
  start: number;
  end: number;
}

export interface Comment {
  id: string;
  doc_id: string;
  anchor: CommentAnchor | null;
  body: string;
  author: UserBrief;
  replies: Comment[];
  resolved: boolean;
  created_at: string;
}

export interface SearchHit {
  doc_id: string;
  space_id: string;
  doc_title: string;
  snippet: string;
  updated_at: string;
}

export interface MediaMeta {
  key: string;
  url: string;
  file_name: string;
  size: number;
  mime: string;
  created_at: string;
}

export interface ShareLink {
  token: string;
  url: string;
  resource_type: 'document' | 'space';
  resource_id: string;
  created_at: string;
}

export interface PublicDocument {
  document: DocumentMeta;
  content: DocumentContent;
}

export interface PublicSpace {
  space: Space;
  documents: DocumentMeta[];
}

export interface SpacePublic {
  is_public: boolean;
  slug: string | null;
  url: string | null;
}

export interface PublicSpaceSummary {
  token: string;
  slug: string;
  space_id: string;
  name: string;
  description: string;
  doc_count: number;
  updated_at: string;
}

export interface AuditLog {
  id: string;
  space_id: string;
  actor: UserBrief;
  action: string;
  target_type: string;
  target_id: string | null;
  details: Record<string, unknown> | null;
  created_at: string;
}

export interface SiteSettings {
  site_name: string;
  site_short_name: string;
  site_subtitle: string;
  site_description: string;
  logo_url: string;
  creator_name: string;
  creator_url: string;
  footer_text: string;
  contact_email: string;
  allow_registration: boolean;
  updated_at: string;
}

export interface AdminUser {
  id: string;
  email: string;
  name: string;
  avatar_url: string;
  totp_enabled: boolean;
  is_disabled: boolean;
  is_site_admin: boolean;
  created_at: string;
}

export interface CreatedUser {
  user: AdminUser;
  temporary_password: string | null;
}

export interface ImportUsersResult {
  created: number;
  skipped: number;
  errors: { row: number; email: string; message: string }[];
  temporary_passwords: { email: string; password: string }[];
}

export interface ApiErrorBody {
  error: {
    code: string;
    message: string;
    details?: Record<string, unknown>;
  };
}
