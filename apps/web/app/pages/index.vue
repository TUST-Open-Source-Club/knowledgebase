<script setup lang="ts">
  useHead({ title: '开源协会知识库' });
</script>

<template>
  <section class="landing">
    <div class="hero">
      <p class="eyebrow">TUST Open Source Club · KnowledgeBase</p>
      <h1>让知识在连接中<br />持续生长</h1>
      <p class="lead">
        类语雀的社团知识库：空间、文档、历史版本与权限协作。
        把项目经验、技术笔记和共同记忆留在一个可检索的地方。
      </p>
      <div class="actions">
        <NuxtLink class="primary-link" to="/spaces">进入知识空间</NuxtLink>
        <NuxtLink class="secondary-link" to="/login">登录</NuxtLink>
      </div>
    </div>

    <div class="feature-grid">
      <article>
        <span>01</span>
        <h2>空间与权限</h2>
        <p>按空间组织文档，用 OWNER / ADMIN / EDITOR / VIEWER 控制读写边界。</p>
      </article>
      <article>
        <span>02</span>
        <h2>Markdown 编辑</h2>
        <p>Milkdown 所见即所得编辑，自动保存，每次保存留下可回滚的版本。</p>
      </article>
      <article>
        <span>03</span>
        <h2>版本与评论</h2>
        <p>查看历史版本、对比差异、回滚内容，并在文档内讨论。</p>
      </article>
    </div>
  </section>
</template>

<style scoped>
  .landing {
    max-width: 76rem;
    padding: 4rem 1.5rem 5rem;
    margin: 0 auto;
  }
  .hero {
    max-width: 48rem;
    padding: 3rem 0 4rem;
  }
  .eyebrow {
    margin: 0 0 1rem;
    color: #e86f4f;
    font-size: 0.78rem;
    font-weight: 700;
    letter-spacing: 0.16em;
    text-transform: uppercase;
  }
  h1 {
    margin: 0;
    font-size: clamp(2.6rem, 7vw, 5.4rem);
    line-height: 1.02;
    letter-spacing: -0.07em;
  }
  .lead {
    max-width: 36rem;
    margin: 1.5rem 0 0;
    color: #5b6472;
    font-size: 1.05rem;
    line-height: 1.8;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.8rem;
    margin-top: 2rem;
  }
  .primary-link,
  .secondary-link {
    padding: 0.85rem 1.2rem;
    border-radius: 0.9rem;
    font-weight: 700;
    text-decoration: none;
  }
  .primary-link {
    background: #171b25;
    color: #fff;
  }
  .secondary-link {
    border: 1px solid #dfe4ec;
    background: #fff;
    color: #171b25;
  }
  .feature-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(16rem, 1fr));
    gap: 1rem;
  }
  article {
    padding: 1.5rem;
    border: 1px solid rgb(23 27 37 / 8%);
    border-radius: 1.2rem;
    background: rgb(255 255 255 / 78%);
    backdrop-filter: blur(12px);
  }
  article span {
    color: #e86f4f;
    font-size: 0.75rem;
    font-weight: 700;
    letter-spacing: 0.12em;
  }
  h2 {
    margin: 1.2rem 0 0.5rem;
    font-size: 1.1rem;
  }
  article p {
    margin: 0;
    color: #6b7280;
    font-size: 0.9rem;
    line-height: 1.7;
  }
</style>
