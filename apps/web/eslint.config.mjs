import { createConfigForNuxt } from '@nuxt/eslint-config';

export default [
  ...(await createConfigForNuxt()),
  {
    files: ['**/*.vue'],
    rules: {
      // Prettier 会把 void 元素格式化为自闭合；允许两种写法，避免与格式化工具冲突。
      'vue/html-self-closing': ['warn', { html: { void: 'any' } }],
    },
  },
  {
    // shadcn 和 Vue Bits 组件由上游维护，项目只检查自己的包装层。
    ignores: [
      'app/components/ui/**',
      'app/components/CardNav/**',
      'app/components/SpecularButton/**',
    ],
  },
];
