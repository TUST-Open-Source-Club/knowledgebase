// 轻量 HTTP 客户端：统一 base URL、Bearer Token、刷新令牌与错误解析。

import type { ApiErrorBody, AuthTokens } from '~/types/api';

let API_BASE = 'http://127.0.0.1:8080/api/v1';

/** 由 Nuxt 插件在启动时注入运行时 API 地址。 */
export function configureApiBase(base: string): void {
  API_BASE = base.replace(/\/$/, '');
}

const ACCESS_TOKEN_KEY = 'kb.access_token';
const REFRESH_TOKEN_KEY = 'kb.refresh_token';

export class ApiError extends Error {
  status: number;
  code: string;
  details?: Record<string, unknown>;

  constructor(status: number, code: string, message: string, details?: Record<string, unknown>) {
    super(message);
    this.name = 'ApiError';
    this.status = status;
    this.code = code;
    this.details = details;
  }
}

function storage(): Storage | null {
  if (typeof window === 'undefined') return null;
  return window.localStorage;
}

export function getAccessToken(): string | null {
  return storage()?.getItem(ACCESS_TOKEN_KEY) ?? null;
}

export function getRefreshToken(): string | null {
  return storage()?.getItem(REFRESH_TOKEN_KEY) ?? null;
}

const ACCESS_COOKIE = 'kb_access_token';

function setCookie(name: string, value: string, maxAgeSeconds: number): void {
  if (typeof document === 'undefined') return;
  document.cookie = `${name}=${encodeURIComponent(value)}; Path=/; SameSite=Lax; Max-Age=${maxAgeSeconds}`;
}

function deleteCookie(name: string): void {
  if (typeof document === 'undefined') return;
  document.cookie = `${name}=; Path=/; SameSite=Lax; Max-Age=0`;
}

export function setTokens(tokens: Pick<AuthTokens, 'access_token' | 'refresh_token'>): void {
  storage()?.setItem(ACCESS_TOKEN_KEY, tokens.access_token);
  storage()?.setItem(REFRESH_TOKEN_KEY, tokens.refresh_token);
  // 媒体 <img>/<a> 无法附加 Authorization 头，用 Cookie 提供只读访问。
  setCookie(ACCESS_COOKIE, tokens.access_token, 2 * 60 * 60);
}

export function clearTokens(): void {
  storage()?.removeItem(ACCESS_TOKEN_KEY);
  storage()?.removeItem(REFRESH_TOKEN_KEY);
  deleteCookie(ACCESS_COOKIE);
}

let refreshPromise: Promise<boolean> | null = null;

async function refreshTokens(): Promise<boolean> {
  if (refreshPromise) return refreshPromise;
  refreshPromise = (async () => {
    const refreshToken = getRefreshToken();
    if (!refreshToken) return false;
    const response = await fetch(`${API_BASE}/auth/refresh`, {
      method: 'POST',
      credentials: 'include',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ refresh_token: refreshToken }),
    });
    if (!response.ok) {
      clearTokens();
      return false;
    }
    const tokens = (await response.json()) as AuthTokens;
    setTokens(tokens);
    return true;
  })().finally(() => {
    refreshPromise = null;
  });
  return refreshPromise;
}

function extractFieldMessages(details?: Record<string, unknown>): string {
  const fields = details?.fields;
  if (!Array.isArray(fields) || fields.length === 0) return '';
  return fields
    .map((item) =>
      typeof item === 'object' &&
      item !== null &&
      'message' in item &&
      typeof item.message === 'string'
        ? item.message.trim()
        : ''
    )
    .filter(Boolean)
    .join('；');
}

async function parseError(response: Response): Promise<ApiError> {
  let code = 'INTERNAL';
  let message = `请求失败（${response.status}）`;
  let details: Record<string, unknown> | undefined;
  try {
    const body = (await response.json()) as ApiErrorBody;
    if (body?.error) {
      code = body.error.code;
      details = body.error.details;
      message = extractFieldMessages(details) || body.error.message;
    }
  } catch {
    // 非 JSON 错误响应，保留默认文案。
  }
  return new ApiError(response.status, code, message, details);
}

export interface ApiRequestOptions {
  method?: 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE';
  body?: unknown;
  auth?: boolean;
  retryOnUnauthorized?: boolean;
}

export async function apiFetch<T>(path: string, options: ApiRequestOptions = {}): Promise<T> {
  const { method = 'GET', body, auth = true, retryOnUnauthorized = true } = options;
  const headers: Record<string, string> = {};
  const token = getAccessToken();
  if (auth && token) headers.Authorization = `Bearer ${token}`;

  let payload: BodyInit | undefined;
  if (body instanceof FormData) {
    payload = body;
  } else if (body !== undefined) {
    headers['Content-Type'] = 'application/json';
    payload = JSON.stringify(body);
  }

  const response = await fetch(`${API_BASE}${path}`, {
    method,
    credentials: 'include',
    headers,
    body: payload,
  });

  if (
    response.status === 401 &&
    auth &&
    retryOnUnauthorized &&
    getRefreshToken() &&
    !path.startsWith('/auth/refresh')
  ) {
    const refreshed = await refreshTokens();
    if (refreshed) {
      return apiFetch<T>(path, { ...options, retryOnUnauthorized: false });
    }
  }

  if (!response.ok) throw await parseError(response);
  if (response.status === 204) return undefined as T;
  return (await response.json()) as T;
}

export function apiUrl(path: string): string {
  return `${API_BASE}${path}`;
}

/// API 服务的源（用于把 `/api/v1/media/...` 转成可直接放进 Markdown 的绝对地址）。
export function apiOrigin(): string {
  try {
    const base = new URL(
      API_BASE,
      typeof window === 'undefined' ? undefined : window.location.origin
    );
    return base.origin;
  } catch {
    return '';
  }
}

/// Yjs WebSocket 基地址（把 http(s) 换成 ws(s)）。
export function apiWsBase(): string {
  const base = apiUrl('/ws');
  if (base.startsWith('/')) {
    const protocol =
      typeof window !== 'undefined' && window.location.protocol === 'https:' ? 'wss:' : 'ws:';
    const host = typeof window !== 'undefined' ? window.location.host : '';
    return `${protocol}//${host}${base}`;
  }
  return base.replace(/^http/, 'ws');
}
