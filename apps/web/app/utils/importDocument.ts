import mammoth from 'mammoth/mammoth.browser';
import TurndownService from 'turndown';
import { gfm } from 'turndown-plugin-gfm';

const turndown = new TurndownService({
  headingStyle: 'atx',
  codeBlockStyle: 'fenced',
  bulletListMarker: '-',
});
turndown.use(gfm);

function tableToMarkdown(node: HTMLElement): string {
  const rows = Array.from(node.querySelectorAll('tr'))
    .map((row) =>
      Array.from(row.children)
        .filter((cell) => cell.tagName === 'TD' || cell.tagName === 'TH')
        .map((cell) => (cell.textContent ?? '').replace(/\s+/g, ' ').trim().replace(/\|/g, '\\|'))
    )
    .filter((row) => row.length > 0);
  if (rows.length === 0) return '';
  const columns = Math.max(...rows.map((row) => row.length));
  const normalize = (row: string[]) => [
    ...row,
    ...Array.from({ length: columns - row.length }, () => ''),
  ];
  const header = normalize(rows[0] ?? []);
  const body = rows.slice(1).map(normalize);
  return `\n| ${header.join(' | ')} |\n| ${header.map(() => '---').join(' | ')} |\n${body
    .map((row) => `| ${row.join(' | ')} |`)
    .join('\n')}\n`;
}

turndown.addRule('wordTable', {
  filter: 'table',
  replacement: (_content, node) => tableToMarkdown(node as HTMLElement),
});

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
