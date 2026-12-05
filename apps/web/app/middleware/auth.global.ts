const PROTECTED_PREFIXES = [
  '/spaces',
  '/documents',
  '/workspace',
  '/settings',
  '/search',
  '/admin',
];

export default defineNuxtRouteMiddleware(async (to) => {
  // 令牌保存在浏览器 localStorage，服务端渲染阶段没有登录态；
  // 客户端首次导航时再初始化，避免 SSR 阶段误跳转。
  if (import.meta.server) return;

  const auth = useAuthStore();
  await auth.init();

  const isProtected = PROTECTED_PREFIXES.some(
    (prefix) => to.path === prefix || to.path.startsWith(`${prefix}/`)
  );

  if (isProtected && !auth.isAuthenticated) {
    return navigateTo(`/login?redirect=${encodeURIComponent(to.fullPath)}`);
  }

  if ((to.path === '/login' || to.path === '/register') && auth.isAuthenticated) {
    return navigateTo('/spaces');
  }
});
