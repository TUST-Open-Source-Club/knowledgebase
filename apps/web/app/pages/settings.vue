<script setup lang="ts">
  import { ApiError } from '@infrastructure/http/client';
  import { authApi } from '@infrastructure/http/api';
  import QRCode from 'qrcode';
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
  const qrDataUrl = ref('');
  const pastedSecret = ref('');
  const copiedSecret = ref(false);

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

  async function setupTotp(secret?: string) {
    error.value = '';
    message.value = '';
    copiedSecret.value = false;
    try {
      const result = await authApi.totpSetup(secret);
      totpSecret.value = result.secret;
      totpUrl.value = result.otpauth_url;
      qrDataUrl.value = await QRCode.toDataURL(result.otpauth_url, {
        width: 220,
        margin: 1,
        errorCorrectionLevel: 'M',
      });
      message.value = secret
        ? '已使用你粘贴的密钥，请扫码或手动输入后验证。'
        : '已生成 TOTP 密钥，请扫码或手动输入后验证。';
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '生成 TOTP 密钥失败';
    }
  }

  function usePastedSecret() {
    if (!pastedSecret.value.trim()) {
      error.value = '请先粘贴认证器密钥';
      return;
    }
    void setupTotp(pastedSecret.value.trim());
  }

  async function copyTotpSecret() {
    if (!totpSecret.value) return;
    try {
      await navigator.clipboard.writeText(totpSecret.value);
      copiedSecret.value = true;
      window.setTimeout(() => (copiedSecret.value = false), 1500);
    } catch {
      window.prompt('复制 TOTP 密钥', totpSecret.value);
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
      qrDataUrl.value = '';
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
          <div class="totp-actions">
            <button class="btn btn-secondary" type="button" @click="setupTotp()">生成新密钥</button>
            <div class="paste-secret">
              <input
                v-model="pastedSecret"
                class="input"
                placeholder="或粘贴已有认证器密钥"
                autocomplete="off"
              />
              <button class="btn btn-ghost" type="button" @click="usePastedSecret">
                使用此密钥
              </button>
            </div>
          </div>
          <div v-if="totpSecret" class="totp-box">
            <div class="totp-setup">
              <div class="totp-qr">
                <img v-if="qrDataUrl" :src="qrDataUrl" alt="两步验证二维码" />
                <span v-else>二维码生成中…</span>
              </div>
              <div class="totp-copy">
                <p class="totp-label">扫描二维码，或手动输入密钥</p>
                <p class="totp-secret-line">
                  <code>{{ totpSecret }}</code>
                  <button type="button" class="copy-secret" @click="copyTotpSecret">
                    {{ copiedSecret ? '已复制' : '复制' }}
                  </button>
                </p>
                <p class="totp-url">{{ totpUrl }}</p>
              </div>
            </div>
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
  .totp-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.7rem;
  }
  .paste-secret {
    display: flex;
    gap: 0.35rem;
    flex: 1;
    min-width: 16rem;
  }
  .paste-secret .input {
    min-width: 0;
  }
  .totp-box {
    display: grid;
    gap: 0.8rem;
    padding: 1rem;
    margin-top: 0.9rem;
    border-radius: var(--radius-md);
    background: #faf9f6;
  }
  .totp-setup {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 1rem;
  }
  .totp-qr {
    display: grid;
    width: 180px;
    height: 180px;
    flex: 0 0 180px;
    place-items: center;
    border: 1px solid #ece8e1;
    border-radius: 10px;
    background: #fff;
    color: var(--muted-ink);
    font-size: 0.7rem;
  }
  .totp-qr img {
    width: 100%;
    height: 100%;
    border-radius: 9px;
  }
  .totp-copy {
    display: grid;
    flex: 1;
    min-width: 13rem;
    gap: 0.45rem;
  }
  .totp-label {
    margin: 0;
    color: var(--muted-ink);
    font-size: 0.72rem;
  }
  .totp-secret-line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.45rem;
    margin: 0;
  }
  .totp-secret-line code {
    padding: 0.3rem 0.45rem;
    border-radius: 5px;
    background: #fff;
    color: var(--ink-soft);
    font-size: 0.7rem;
    word-break: break-all;
  }
  .copy-secret {
    padding: 0.2rem 0.4rem;
    border: 1px solid #e7e3dc;
    border-radius: 4px;
    background: #fff;
    color: var(--accent);
    font: inherit;
    font-size: 0.65rem;
    cursor: pointer;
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
