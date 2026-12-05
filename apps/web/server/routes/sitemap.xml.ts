// 为搜索引擎提供公开分享页的 sitemap；数据来自后端公开接口，不包含私有空间。
export default defineEventHandler(async (event) => {
  const origin = getRequestURL(event).origin;
  const config = useRuntimeConfig(event);
  const base = String(config.apiInternalBase || config.public.apiBase).replace(/\/$/, '');
  const spaces = await $fetch<{
    items: { token: string; slug?: string; space_id: string; updated_at: string }[];
  }>(`${base}/public/spaces?page=1&page_size=100`);

  const urls: string[] = [];
  for (const space of spaces.items) {
    urls.push(
      `<url><loc>${origin}/p/${space.slug || space.token}</loc><lastmod>${space.updated_at}</lastmod></url>`
    );
    try {
      const detail = await $fetch<{
        documents: { id: string; updated_at: string }[];
      }>(`${base}/public/spaces/${space.token}`);
      for (const document of detail.documents) {
        urls.push(
          `<url><loc>${origin}/p/${space.slug || space.token}/${document.id}</loc><lastmod>${document.updated_at}</lastmod></url>`
        );
      }
    } catch {
      // 单个空间失败不影响其余 sitemap。
    }
  }

  const xml = `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
<url><loc>${origin}/</loc></url>
${urls.join('\n')}
</urlset>`;
  setHeader(event, 'Content-Type', 'application/xml; charset=utf-8');
  return xml;
});
