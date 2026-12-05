import { configureApiBase } from '@infrastructure/http/client';

// SSR 在容器内通过服务名访问后端；浏览器仍使用 public.apiBase。
export default defineNuxtPlugin(() => {
  const config = useRuntimeConfig();
  configureApiBase(config.apiInternalBase || config.public.apiBase);
});
