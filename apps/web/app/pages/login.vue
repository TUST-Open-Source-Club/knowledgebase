<script setup lang="ts">
  import { ApiError } from '@infrastructure/http/client';
  definePageMeta({ layout: 'auth' });

  useHead({ title: '登录' });
  const auth = useAuthStore();
  const site = await useSiteSettings();
  const route = useRoute();
  const email = ref('');
  const password = ref('');
  const code = ref('');
  const challengeId = ref('');
  const error = ref('');
  const submitting = ref(false);

  async function submit() {
    error.value = '';
    submitting.value = true;
    try {
      if (challengeId.value) {
        await auth.login2fa(challengeId.value, code.value);
      } else {
        const result = await auth.login(email.value, password.value);
        if (result.twoFactorRequired) {
          challengeId.value = result.challengeId ?? '';
          error.value = '该账号已启用两步验证，请输入认证器中的 6 位验证码。';
          return;
        }
      }
      const redirect = typeof route.query.redirect === 'string' ? route.query.redirect : '/spaces';
      await navigateTo(redirect);
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '登录失败，请稍后重试';
    } finally {
      submitting.value = false;
    }
  }
</script>

<template>
  <section class="auth-form-wrap">
    <div class="auth-form-head">
      <p class="eyebrow">Welcome back</p>
      <h1>登录{{ site.site_short_name }}</h1>
      <p>继续整理属于社团的知识。</p>
    </div>

    <form class="auth-form" @submit.prevent="submit">
      <label class="field">
        <span>邮箱</span>
        <input
          v-model="email"
          class="input"
          type="email"
          autocomplete="email"
          placeholder="you@example.com"
          required
          :disabled="Boolean(challengeId)"
        />
      </label>
      <label class="field">
        <span>密码</span>
        <input
          v-model="password"
          class="input"
          type="password"
          autocomplete="current-password"
          placeholder="输入密码"
          required
          :disabled="Boolean(challengeId)"
        />
      </label>
      <label v-if="challengeId" class="field">
        <span>两步验证码</span>
        <input
          v-model="code"
          class="input"
          inputmode="numeric"
          maxlength="6"
          autocomplete="one-time-code"
          placeholder="6 位验证码"
          required
        />
      </label>

      <p v-if="error" class="alert">{{ error }}</p>

      <button class="btn btn-primary btn-block auth-submit" type="submit" :disabled="submitting">
        {{ submitting ? '处理中…' : challengeId ? '验证并登录' : '登录' }}
      </button>
    </form>

    <p class="auth-switch">还没有账号？<NuxtLink to="/register">创建一个</NuxtLink></p>
    <p class="auth-legal">登录即表示同意以 AGPL-3.0 许可证参与共同维护。</p>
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
