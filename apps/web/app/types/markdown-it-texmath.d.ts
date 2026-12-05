declare module 'markdown-it-texmath' {
  import type MarkdownIt from 'markdown-it';

  interface TexmathOptions {
    engine: unknown;
    delimiters?: 'dollars' | 'brackets' | 'gitlab' | 'julia' | 'kramdown' | 'beg_end' | '*';
    katexOptions?: Record<string, unknown>;
  }

  const texmath: (md: MarkdownIt, options: TexmathOptions) => void;
  export default texmath;
}
