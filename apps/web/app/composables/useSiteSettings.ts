import type { SiteSettings } from '~/types/api';

export const defaultSiteSettings: SiteSettings = {
  site_name: '天穹 KnowledgeBase',
  site_short_name: '天穹',
  site_subtitle: '开源协会知识库',
  site_description:
    '天津科技大学开放原子开源协会的类语雀知识库：空间、文档、版本、评论、搜索与实时协作。',
  logo_url: '/icon/favicon.svg',
  creator_name: '天津科技大学开放原子开源协会',
  creator_url: 'https://github.com/TUST-Open-Source-Club',
  footer_text: '知识在连接中持续生长',
  contact_email: '',
  allow_registration: true,
  updated_at: '',
};

/**
 * 站点身份配置：SSR 时由后端 `/site` 提供，客户端复用同一 payload。
 * 所有布局、标题与公开页都应从这里读取名称 / Logo / 创建者信息。
 */
export async function useSiteSettings() {
  const config = useRuntimeConfig();
  const site = useState<SiteSettings>('site-settings', () => ({ ...defaultSiteSettings }));
  const { data } = await useFetch<SiteSettings>('/site', {
    baseURL: config.public.apiBase,
    key: 'site-settings',
    default: () => ({ ...defaultSiteSettings }),
  });
  if (data.value) Object.assign(site.value, data.value);
  return site;
}
