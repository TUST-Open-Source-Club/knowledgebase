import { configureApiBase } from '@infrastructure/http/client';

export default defineNuxtPlugin(() => {
  const config = useRuntimeConfig();
  configureApiBase(config.public.apiBase);
});
