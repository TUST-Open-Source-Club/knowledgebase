import mammoth from 'mammoth/mammoth.browser';
import TurndownService from 'turndown';
import { gfm } from 'turndown-plugin-gfm';

const turndown = new TurndownService({
  headingStyle: 'atx',
  codeBlockStyle: 'fenced',
  bulletListMarker: '-',
});
turndown.use(gfm);

/** 把 Markdown / Word (.docx) 文件转成可直接保存的 Markdown。 */
export async function fileToMarkdown(file: File): Promise<string> {
  const name = file.name.toLowerCase();
  if (name.endsWith('.md') || name.endsWith('.markdown')) {
    return file.text();
  }
  if (name.endsWith('.docx')) {
    const result = await mammoth.convertToHtml({ arrayBuffer: await file.arrayBuffer() });
    return turndown.turndown(result.value);
  }
  throw new Error('只支持 .md / .markdown / .docx 文件');
}

export function fileTitle(file: File): string {
  return file.name.replace(/\.(md|markdown|docx)$/i, '').trim() || '导入文档';
}
