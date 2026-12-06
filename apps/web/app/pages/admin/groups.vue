<script setup lang="ts">
  definePageMeta({ layout: 'app' });
  await navigateTo('/admin/users?tab=groups', { replace: true });
</script>

<template>
  <section class="app-page"><p class="muted">正在打开账号与用户组管理…</p></section>
</template>
