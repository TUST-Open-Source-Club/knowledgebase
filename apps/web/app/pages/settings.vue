<script setup lang="ts">
  import { ApiError } from '@infrastructure/http/client';
  import { authApi } from '@infrastructure/http/api';
  definePageMeta({ layout: 'app' });

  useHead({ title: '账号设置' });
  const auth = useAuthStore();
  const message = ref('');
  const error = ref('');
  const busy = ref(false);

  const name = ref('');
  const avatarUrl = ref('');
  const oldPassword = ref('');
  const newPassword = ref('');
  const totpSecret = ref('');
  const totpUrl = ref('');
  const totpCode = ref('');

  function fill() {
    name.value = auth.user?.name ?? '';
    avatarUrl.value = auth.user?.avatar_url ?? '';
  }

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
    fill();
  });
</script>

<template>
  <section class="app-page">
    <header class="page-head">
      <div>
        <p class="eyebrow">Account</p>
        <h1 class="page-title">账号设置</h1>
        <p class="page-sub">{{ auth.user?.email }}</p>
      </div>
      <div v-if="auth.user?.is_site_admin" class="head-admin">
        <NuxtLink class="btn btn-secondary btn-sm" to="/admin/site">系统管理</NuxtLink>
        <span class="badge badge-green">站点管理员</span>
      </div>
    </header>

    <p v-if="message" class="note">{{ message }}</p>
    <p v-if="error" class="alert">{{ error }}</p>

    <div class="settings-grid">
      <section class="panel panel-pad">
        <div class="panel-head">
          <h2>个人资料</h2>
          <span class="meta">仅自己可见邮箱</span>
        </div>
        <form class="settings-form" @submit.prevent="saveProfile">
          <label class="field"
            ><span>昵称</span
            ><input v-model="name" class="input" maxlength="32" minlength="2" required
          /></label>
          <label class="field"
            ><span>头像地址</span
            ><input v-model="avatarUrl" class="input" maxlength="512" placeholder="https://…"
          /></label>
          <button class="btn btn-primary" type="submit" :disabled="busy">保存资料</button>
        </form>
      </section>

      <section class="panel panel-pad">
        <div class="panel-head">
          <h2>修改密码</h2>
          <span class="meta">其他设备会退出</span>
        </div>
        <form class="settings-form" @submit.prevent="changePassword">
          <label class="field"
            ><span>旧密码</span
            ><input
              v-model="oldPassword"
              class="input"
              type="password"
              autocomplete="current-password"
              required
          /></label>
          <label class="field"
            ><span>新密码</span
            ><input
              v-model="newPassword"
              class="input"
              type="password"
              autocomplete="new-password"
              minlength="8"
              required
          /></label>
          <button class="btn btn-primary" type="submit" :disabled="busy">修改密码</button>
        </form>
      </section>

      <section class="panel panel-pad wide">
        <div class="panel-head">
          <div>
            <h2>两步验证（TOTP）</h2>
            <p class="hint">使用认证器 App 生成 6 位验证码。</p>
          </div>
          <span class="badge" :class="auth.user?.totp_enabled ? 'badge-green' : 'badge-ink'">
            {{ auth.user?.totp_enabled ? '已启用' : '未启用' }}
          </span>
        </div>
        <template v-if="!auth.user?.totp_enabled">
          <button class="btn btn-secondary" type="button" @click="setupTotp">生成密钥</button>
          <div v-if="totpSecret" class="totp-box">
            <p>
              密钥：<code>{{ totpSecret }}</code>
            </p>
            <p class="totp-url">{{ totpUrl }}</p>
            <div class="inline-form">
              <input
                v-model="totpCode"
                class="input"
                inputmode="numeric"
                maxlength="6"
                placeholder="输入 6 位验证码"
              />
              <button class="btn btn-primary" type="button" @click="enableTotp">
                启用两步验证
              </button>
            </div>
          </div>
        </template>
        <template v-else>
          <div class="inline-form">
            <input
              v-model="totpCode"
              class="input"
              inputmode="numeric"
              maxlength="6"
              placeholder="输入当前验证码"
            />
            <button class="btn btn-danger" type="button" @click="disableTotp">解绑两步验证</button>
          </div>
        </template>
      </section>
    </div>
  </section>
</template>

<style scoped>
  .head-admin {
    display: flex;
    align-items: center;
    gap: 0.6rem;
  }
  .settings-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 1rem;
    align-items: start;
  }
  .wide {
    grid-column: 1 / -1;
  }
  .settings-form {
    display: grid;
    gap: 0.8rem;
    margin-top: 1rem;
  }
  .hint {
    margin: 0.35rem 0 0;
    color: var(--muted-ink);
    font-size: 0.74rem;
    line-height: 1.6;
  }
  .totp-box {
    display: grid;
    gap: 0.6rem;
    padding: 1rem;
    margin-top: 0.9rem;
    border-radius: var(--radius-md);
    background: #faf9f6;
  }
  .totp-box p {
    margin: 0;
    font-size: 0.8rem;
  }
  .totp-url {
    overflow-wrap: anywhere;
    color: var(--muted-ink);
    font-size: 0.68rem !important;
  }
  code {
    padding: 0.1rem 0.3rem;
    border-radius: 4px;
    background: #fff;
  }
  .inline-form {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin-top: 0.8rem;
  }
  .inline-form .input {
    max-width: 14rem;
  }
  @media (max-width: 760px) {
    .settings-grid {
      grid-template-columns: 1fr;
    }
    .wide {
      grid-column: auto;
    }
  }
</style>
