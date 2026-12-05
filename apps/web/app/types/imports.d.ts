declare module 'mammoth/mammoth.browser' {
  const mammoth: {
    convertToHtml(input: {
      arrayBuffer: ArrayBuffer;
    }): Promise<{ value: string; messages: unknown[] }>;
  };
  export default mammoth;
}

declare module 'turndown-plugin-gfm' {
  import type TurndownService from 'turndown';
  export const gfm: TurndownService.Plugin;
  export const tables: TurndownService.Plugin;
  export const strikethrough: TurndownService.Plugin;
  export const taskListItems: TurndownService.Plugin;
}
