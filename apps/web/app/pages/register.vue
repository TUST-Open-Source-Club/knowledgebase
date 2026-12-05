<script setup lang="ts">
  import { ApiError } from '@infrastructure/http/client';

  useHead({ title: '注册 · 开源协会知识库' });
  const auth = useAuthStore();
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
  <section class="auth-page">
    <div class="auth-card">
      <p class="auth-eyebrow">KnowledgeBase / Firmament</p>
      <h1>创建账号</h1>
      <p class="auth-subtitle">加入协会知识库，开始沉淀。</p>

      <form class="auth-form" @submit.prevent="submit">
        <label>
          <span>昵称</span>
          <input
            v-model="name"
            type="text"
            minlength="2"
            maxlength="32"
            autocomplete="nickname"
            required
          />
        </label>
        <label>
          <span>邮箱</span>
          <input v-model="email" type="email" autocomplete="email" required />
        </label>
        <label>
          <span>密码</span>
          <input
            v-model="password"
            type="password"
            minlength="8"
            autocomplete="new-password"
            placeholder="至少 8 位，包含字母与数字"
            required
          />
        </label>

        <p v-if="error" class="auth-error">{{ error }}</p>

        <button class="auth-primary" type="submit" :disabled="submitting">
          {{ submitting ? '创建中…' : '注册并登录' }}
        </button>
      </form>

      <p class="auth-switch">已有账号？<NuxtLink to="/login">登录</NuxtLink></p>
    </div>
  </section>
</template>

<style scoped>
  .auth-page {
    display: grid;
    min-height: calc(100dvh - 12rem);
    padding: 3rem 1.5rem;
    place-items: center;
  }

  .auth-card {
    width: min(100%, 26rem);
    padding: 2.25rem;
    border: 1px solid rgb(255 255 255 / 65%);
    border-radius: 1.75rem;
    background: rgb(255 255 255 / 82%);
    box-shadow: 0 30px 80px rgb(23 27 37 / 10%);
    backdrop-filter: blur(18px);
  }

  .auth-eyebrow {
    margin: 0 0 0.5rem;
    color: #e86f4f;
    font-size: 0.75rem;
    font-weight: 700;
    letter-spacing: 0.16em;
    text-transform: uppercase;
  }

  h1 {
    margin: 0;
    font-size: 2rem;
    letter-spacing: -0.04em;
  }

  .auth-subtitle {
    margin: 0.5rem 0 1.75rem;
    color: #6b7280;
  }

  .auth-form {
    display: grid;
    gap: 1rem;
  }

  label {
    display: grid;
    gap: 0.4rem;
    color: #374151;
    font-size: 0.875rem;
    font-weight: 600;
  }

  input {
    width: 100%;
    padding: 0.8rem 0.95rem;
    border: 1px solid #e5e7eb;
    border-radius: 0.8rem;
    background: #fff;
    color: #111827;
    font: inherit;
    outline: none;
    transition:
      border-color 0.15s ease,
      box-shadow 0.15s ease;
  }

  input:focus {
    border-color: #e86f4f;
    box-shadow: 0 0 0 3px rgb(232 111 79 / 14%);
  }

  .auth-primary {
    margin-top: 0.35rem;
    padding: 0.85rem 1rem;
    border: 0;
    border-radius: 0.9rem;
    background: #171b25;
    color: #fff;
    font: inherit;
    font-weight: 700;
    cursor: pointer;
  }

  .auth-primary:disabled {
    opacity: 0.6;
    cursor: wait;
  }

  .auth-error {
    margin: 0;
    padding: 0.7rem 0.8rem;
    border-radius: 0.7rem;
    background: #fff1ec;
    color: #b43c1f;
    font-size: 0.85rem;
  }

  .auth-switch {
    margin: 1.5rem 0 0;
    color: #6b7280;
    font-size: 0.9rem;
    text-align: center;
  }

  .auth-switch a {
    color: #e86f4f;
    font-weight: 700;
  }
</style>
