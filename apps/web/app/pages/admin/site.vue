<script setup lang="ts">
  import { ApiError } from '@infrastructure/http/client';
  import { siteApi } from '@infrastructure/http/api';
  definePageMeta({ layout: 'app' });
  useHead({ title: '站点身份' });
  const auth = useAuthStore();
  const site = await useSiteSettings();
  const message = ref('');
  const error = ref('');
  const saving = ref(false);

  const form = reactive({
    site_name: '',
    site_short_name: '',
    site_subtitle: '',
    site_description: '',
    logo_url: '',
    creator_name: '',
    creator_url: '',
    footer_text: '',
    contact_email: '',
    allow_registration: true,
  });

  function fill() {
    Object.assign(form, {
      site_name: site.value.site_name,
      site_short_name: site.value.site_short_name,
      site_subtitle: site.value.site_subtitle,
      site_description: site.value.site_description,
      logo_url: site.value.logo_url,
      creator_name: site.value.creator_name,
      creator_url: site.value.creator_url,
      footer_text: site.value.footer_text,
      contact_email: site.value.contact_email,
      allow_registration: site.value.allow_registration,
    });
  }

  async function save() {
    saving.value = true;
    error.value = '';
    message.value = '';
    try {
      const updated = await siteApi.update(form);
      Object.assign(site.value, updated);
      message.value = '站点身份已更新，页面与 SEO 会立即生效';
    } catch (cause) {
      error.value = cause instanceof ApiError ? cause.message : '保存站点身份失败';
    } finally {
      saving.value = false;
    }
  }

  onMounted(async () => {
    await auth.init();
    if (!auth.user?.is_site_admin) {
      await navigateTo('/settings');
      return;
    }
    fill();
  });
</script>

<template>
  <section class="app-page">
    <header class="page-head">
      <div>
        <p class="eyebrow">System</p>
        <h1 class="page-title">站点身份</h1>
        <p class="page-sub">站点名称、Logo、创建者与页脚会应用到所有页面、分享页与 SEO 元信息。</p>
      </div>
      <NuxtLink class="btn btn-secondary" to="/admin/users">账号管理</NuxtLink>
    </header>

    <p v-if="message" class="note">{{ message }}</p>
    <p v-if="error" class="alert">{{ error }}</p>

    <section class="panel panel-pad">
      <div class="panel-head">
        <h2>基础身份</h2>
        <span class="badge">站点管理员</span>
      </div>
      <form class="site-form" @submit.prevent="save">
        <label class="field"
          ><span>站点名称</span
          ><input v-model="form.site_name" class="input" maxlength="128" required
        /></label>
        <label class="field"
          ><span>站点简称</span
          ><input v-model="form.site_short_name" class="input" maxlength="64" required
        /></label>
        <label class="field"
          ><span>副标题</span><input v-model="form.site_subtitle" class="input" maxlength="128"
        /></label>
        <label class="field"
          ><span>Logo / favicon 地址</span
          ><input
            v-model="form.logo_url"
            class="input"
            maxlength="512"
            placeholder="/icon/favicon.svg"
        /></label>
        <label class="field span-2"
          ><span>站点描述</span
          ><textarea v-model="form.site_description" class="textarea" maxlength="512" rows="2" />
        </label>
        <label class="field"
          ><span>创建者 / 组织名称</span
          ><input v-model="form.creator_name" class="input" maxlength="255" required
        /></label>
        <label class="field"
          ><span>创建者链接</span
          ><input v-model="form.creator_url" class="input" maxlength="512" placeholder="https://…"
        /></label>
        <label class="field"
          ><span>页脚文案</span><input v-model="form.footer_text" class="input" maxlength="255"
        /></label>
        <label class="field"
          ><span>联系邮箱</span
          ><input v-model="form.contact_email" class="input" maxlength="255" placeholder="可选"
        /></label>
        <label class="toggle span-2">
          <input v-model="form.allow_registration" type="checkbox" />
          <span
            ><strong>允许公开注册</strong
            ><small>关闭后只能由站点管理员在「系统管理 → 账号管理」中创建账号。</small></span
          >
        </label>
        <div class="site-actions span-2">
          <span class="logo-preview"
            ><img :src="form.logo_url || '/icon/favicon.svg'" alt="Logo 预览" />Logo 预览</span
          >
          <button class="btn btn-primary" type="submit" :disabled="saving">
            {{ saving ? '保存中…' : '保存站点身份' }}
          </button>
        </div>
      </form>
    </section>
  </section>
</template>

<style scoped>
  .site-form {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0.8rem;
    margin-top: 1.2rem;
  }
  .span-2 {
    grid-column: 1 / -1;
  }
  .toggle {
    display: flex;
    align-items: flex-start;
    gap: 0.6rem;
    padding: 0.75rem 0.85rem;
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    background: #fbfaf8;
    cursor: pointer;
  }
  .toggle input {
    width: 1rem;
    height: 1rem;
    margin-top: 0.15rem;
    accent-color: var(--accent);
  }
  .toggle span {
    display: grid;
    gap: 0.2rem;
  }
  .toggle strong {
    color: var(--ink-soft);
    font-size: 0.8rem;
  }
  .toggle small {
    color: var(--muted-ink);
    font-size: 0.7rem;
    line-height: 1.5;
  }
  .site-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.8rem;
    padding-top: 0.4rem;
  }
  .logo-preview {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
    color: var(--muted-ink);
    font-size: 0.72rem;
  }
  .logo-preview img {
    width: 30px;
    height: 30px;
    border-radius: 8px;
    border: 1px solid var(--line);
    background: #fff;
  }
  @media (max-width: 760px) {
    .site-form {
      grid-template-columns: 1fr;
    }
    .span-2 {
      grid-column: auto;
    }
  }
</style>
