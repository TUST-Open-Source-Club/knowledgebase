import MarkdownIt from 'markdown-it';
import texmath from 'markdown-it-texmath';
import katex from 'katex';

const markdown = new MarkdownIt({
  html: false,
  linkify: true,
  breaks: true,
  typographer: false,
}).use(texmath, {
  engine: katex,
  delimiters: 'dollars',
  katexOptions: { throwOnError: false, output: 'html' },
});

/** 服务端 / 客户端通用 Markdown → HTML；禁用原始 HTML，避免公开页 XSS。 */
export function renderMarkdown(source: string): string {
  return markdown.render(source);
}

/** 去掉常见 Markdown 标记，用于生成 meta description。 */
export function markdownToText(source: string): string {
  return source
    .replace(/```[\s\S]*?```/g, ' ')
    .replace(/`([^`]*)`/g, '$1')
    .replace(/!\[[^\]]*\]\([^)]*\)/g, ' ')
    .replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/^#{1,6}\s+/gm, '')
    .replace(/^>\s?/gm, '')
    .replace(/[*_~]/g, '')
    .replace(/<[^>]+>/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

/** 生成 150 字以内的 SEO 描述。 */
export function seoDescription(content: string, fallback = ''): string {
  const text = markdownToText(content);
  return (text || fallback).slice(0, 150);
}

/** 公开页已有 H1 标题时，去掉正文开头重复的一级标题。 */
export function stripMatchingTitle(source: string, title: string): string {
  const lines = source.split('\n');
  const firstIndex = lines.findIndex((line) => line.trim().length > 0);
  if (firstIndex === -1) return source;
  const firstLine = lines[firstIndex];
  if (firstLine === undefined) return source;
  const first = firstLine.trim();
  if (first.startsWith('# ') && first.slice(2).trim() === title.trim()) {
    lines.splice(firstIndex, 1);
  }
  return lines.join('\n');
}
