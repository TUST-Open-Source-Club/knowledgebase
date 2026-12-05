/** SSR 使用容器内部地址，客户端使用浏览器可访问的公开地址。 */
export function useApiBase() {
  const config = useRuntimeConfig();
  const base = import.meta.server
    ? config.apiInternalBase || config.public.apiBase
    : config.public.apiBase;
  return String(base).replace(/\/$/, '');
}
