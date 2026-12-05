<script setup lang="ts">
  import { ApiError } from '@infrastructure/http/client';
  definePageMeta({ layout: 'auth' });

  useHead({ title: '注册' });
  const auth = useAuthStore();
  const site = await useSiteSettings();
  const email = ref('');
  const name = ref('');
  const password = ref('');
  const error = ref('');
  const submitting = ref(false);

  async function submit() {
    error.value = '';
    submitting.value = true;
    try {
      await auth.register(email.value, password.value, name.value);
      await navigateTo('/spaces');
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '注册失败，请稍后重试';
    } finally {
      submitting.value = false;
    }
  }
</script>

<template>
  <section class="auth-form-wrap">
    <div class="auth-form-head">
      <p class="eyebrow">Create account</p>
      <h1>创建账号</h1>
      <p>加入协会知识库，开始沉淀。</p>
    </div>

    <div v-if="!site.allow_registration" class="closed">
      <p>站点已关闭公开注册。</p>
      <p>请联系站点管理员为你创建账号，或使用已有账号登录。</p>
      <NuxtLink class="btn btn-primary btn-block" to="/login">返回登录</NuxtLink>
    </div>
    <form v-else class="auth-form" @submit.prevent="submit">
      <label class="field">
        <span>昵称</span>
        <input
          v-model="name"
          class="input"
          type="text"
          minlength="2"
          maxlength="32"
          autocomplete="nickname"
          placeholder="例如：项目成员"
          required
        />
      </label>
      <label class="field">
        <span>邮箱</span>
        <input
          v-model="email"
          class="input"
          type="email"
          autocomplete="email"
          placeholder="you@example.com"
          required
        />
      </label>
      <label class="field">
        <span>密码</span>
        <input
          v-model="password"
          class="input"
          type="password"
          minlength="8"
          autocomplete="new-password"
          placeholder="至少 8 位，包含字母与数字"
          required
        />
      </label>

      <p v-if="error" class="alert">{{ error }}</p>

      <button class="btn btn-primary btn-block auth-submit" type="submit" :disabled="submitting">
        {{ submitting ? '创建中…' : '注册并登录' }}
      </button>
    </form>

    <p class="auth-switch">已有账号？<NuxtLink to="/login">直接登录</NuxtLink></p>
    <p class="auth-legal">账号用于空间协作与权限识别，不会公开展示邮箱。</p>
  </section>
</template>

<style scoped>
  .auth-form-wrap {
    width: min(100%, 23rem);
    margin: 0 auto;
  }
  .auth-form-head h1 {
    margin: 0;
    font-size: 2rem;
    letter-spacing: -0.05em;
  }
  .auth-form-head > p:last-child {
    margin: 0.5rem 0 0;
    color: var(--muted-ink);
    font-size: 0.85rem;
  }
  .auth-form {
    display: grid;
    gap: 0.9rem;
    margin-top: 1.8rem;
  }
  .auth-submit {
    margin-top: 0.3rem;
    padding: 0.8rem 1rem;
  }
  .closed {
    display: grid;
    gap: 0.7rem;
    padding: 1.2rem;
    margin-top: 1.8rem;
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    background: #fbfaf8;
    color: var(--muted-ink);
    font-size: 0.82rem;
    line-height: 1.7;
  }
  .closed p {
    margin: 0;
  }
  .closed .btn {
    margin-top: 0.4rem;
  }
  .auth-switch {
    margin: 1.5rem 0 0;
    color: var(--muted-ink);
    font-size: 0.8rem;
  }
  .auth-switch a {
    color: var(--accent);
    font-weight: 700;
    text-decoration: none;
  }
  .auth-legal {
    margin: 1.6rem 0 0;
    color: #b0b3ba;
    font-size: 0.66rem;
    line-height: 1.6;
  }
</style>
