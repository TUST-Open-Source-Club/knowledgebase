<script setup lang="ts">
  import { ApiError } from '@infrastructure/http/client';
  import { authApi } from '@infrastructure/http/api';

  useHead({ title: '账号设置 · 开源协会知识库' });
  const auth = useAuthStore();
  const message = ref('');
  const error = ref('');
  const busy = ref(false);

  const name = ref(auth.user?.name ?? '');
  const avatarUrl = ref(auth.user?.avatar_url ?? '');
  const oldPassword = ref('');
  const newPassword = ref('');
  const totpSecret = ref('');
  const totpUrl = ref('');
  const totpCode = ref('');

  async function saveProfile() {
    busy.value = true;
    error.value = '';
    message.value = '';
    try {
      await auth.updateProfile({ name: name.value.trim(), avatar_url: avatarUrl.value.trim() });
      message.value = '个人资料已更新';
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '更新失败';
    } finally {
      busy.value = false;
    }
  }

  async function changePassword() {
    busy.value = true;
    error.value = '';
    message.value = '';
    try {
      await authApi.changePassword({
        old_password: oldPassword.value,
        new_password: newPassword.value,
      });
      await auth.logout();
      await navigateTo('/login');
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '修改密码失败';
    } finally {
      busy.value = false;
    }
  }

  async function setupTotp() {
    error.value = '';
    message.value = '';
    try {
      const result = await authApi.totpSetup();
      totpSecret.value = result.secret;
      totpUrl.value = result.otpauth_url;
      message.value = '已生成 TOTP 密钥，请在认证器中添加后输入验证码启用。';
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '生成 TOTP 密钥失败';
    }
  }

  async function enableTotp() {
    error.value = '';
    try {
      await authApi.totpEnable(totpCode.value);
      message.value = '两步验证已启用';
      totpCode.value = '';
      await auth.refreshMe();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '启用失败';
    }
  }

  async function disableTotp() {
    error.value = '';
    try {
      await authApi.totpDisable(totpCode.value);
      message.value = '两步验证已解绑';
      totpCode.value = '';
      totpSecret.value = '';
      totpUrl.value = '';
      await auth.refreshMe();
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '解绑失败';
    }
  }

  onMounted(async () => {
    await auth.init();
    name.value = auth.user?.name ?? '';
    avatarUrl.value = auth.user?.avatar_url ?? '';
  });
</script>

<template>
  <section class="settings-page">
    <p class="breadcrumb"><NuxtLink to="/spaces">知识空间</NuxtLink> / 账号设置</p>
    <h1>账号设置</h1>
    <p class="subtitle">{{ auth.user?.email }}</p>

    <p v-if="message" class="success">{{ message }}</p>
    <p v-if="error" class="alert">{{ error }}</p>

    <div class="grid">
      <section class="panel">
        <h2>个人资料</h2>
        <form @submit.prevent="saveProfile">
          <label
            ><span>昵称</span><input v-model="name" maxlength="32" minlength="2" required
          /></label>
          <label
            ><span>头像地址</span
            ><input v-model="avatarUrl" maxlength="512" placeholder="https://…"
          /></label>
          <button type="submit" :disabled="busy">保存资料</button>
        </form>
      </section>

      <section class="panel">
        <h2>修改密码</h2>
        <form @submit.prevent="changePassword">
          <label
            ><span>旧密码</span
            ><input v-model="oldPassword" type="password" autocomplete="current-password" required
          /></label>
          <label
            ><span>新密码</span
            ><input
              v-model="newPassword"
              type="password"
              autocomplete="new-password"
              minlength="8"
              required
          /></label>
          <button type="submit" :disabled="busy">修改密码</button>
          <small>修改后其他设备的登录态会全部失效。</small>
        </form>
      </section>

      <section class="panel wide">
        <h2>两步验证（TOTP）</h2>
        <p class="status">当前状态：{{ auth.user?.totp_enabled ? '已启用' : '未启用' }}</p>
        <template v-if="!auth.user?.totp_enabled">
          <button type="button" @click="setupTotp">生成密钥</button>
          <div v-if="totpSecret" class="totp-box">
            <p>
              密钥：<code>{{ totpSecret }}</code>
            </p>
            <p class="url">{{ totpUrl }}</p>
            <label
              ><span>认证器验证码</span><input v-model="totpCode" inputmode="numeric" maxlength="6"
            /></label>
            <button type="button" @click="enableTotp">启用两步验证</button>
          </div>
        </template>
        <template v-else>
          <label
            ><span>输入当前验证码以解绑</span
            ><input v-model="totpCode" inputmode="numeric" maxlength="6"
          /></label>
          <button type="button" class="danger" @click="disableTotp">解绑两步验证</button>
        </template>
      </section>
    </div>
  </section>
</template>

<style scoped>
  .settings-page {
    max-width: 64rem;
    padding: 2.5rem 1.5rem 5rem;
    margin: 0 auto;
  }
  .breadcrumb {
    margin: 0 0 1rem;
    color: #9ca3af;
    font-size: 0.85rem;
  }
  .breadcrumb a {
    color: #6b7280;
    text-decoration: none;
  }
  h1 {
    margin: 0;
    font-size: clamp(2rem, 4vw, 2.8rem);
    letter-spacing: -0.05em;
  }
  .subtitle {
    margin: 0.5rem 0 1.5rem;
    color: #6b7280;
  }
  .success,
  .alert {
    padding: 0.8rem 1rem;
    border-radius: 0.8rem;
  }
  .success {
    background: #ecfdf5;
    color: #047857;
  }
  .alert {
    background: #fff1ec;
    color: #b43c1f;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(20rem, 1fr));
    gap: 1rem;
  }
  .panel {
    padding: 1.4rem;
    border: 1px solid rgb(23 27 37 / 8%);
    border-radius: 1.2rem;
    background: #fff;
  }
  .panel.wide {
    grid-column: 1 / -1;
  }
  .panel h2 {
    margin: 0 0 1rem;
    font-size: 1.05rem;
  }
  form {
    display: grid;
    gap: 0.8rem;
  }
  label {
    display: grid;
    gap: 0.35rem;
    color: #374151;
    font-size: 0.82rem;
    font-weight: 600;
  }
  input {
    width: 100%;
    padding: 0.65rem 0.75rem;
    border: 1px solid #e5e7eb;
    border-radius: 0.7rem;
    font: inherit;
    outline: none;
  }
  input:focus {
    border-color: #e86f4f;
    box-shadow: 0 0 0 3px rgb(232 111 79 / 12%);
  }
  button {
    justify-self: start;
    padding: 0.65rem 0.9rem;
    border: 0;
    border-radius: 0.7rem;
    background: #171b25;
    color: #fff;
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.5;
  }
  button.danger {
    border: 1px solid #fecaca;
    background: #fff;
    color: #b91c1c;
  }
  small,
  .status {
    color: #9ca3af;
    font-size: 0.75rem;
  }
  .totp-box {
    display: grid;
    gap: 0.6rem;
    padding: 1rem;
    margin-top: 0.8rem;
    border-radius: 0.8rem;
    background: #f9fafb;
  }
  code {
    padding: 0.15rem 0.3rem;
    border-radius: 0.3rem;
    background: #fff;
  }
  .url {
    overflow-wrap: anywhere;
    color: #6b7280;
    font-size: 0.7rem;
  }
</style>
