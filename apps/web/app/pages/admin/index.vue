<script setup lang="ts">
  definePageMeta({ layout: 'app' });
  await navigateTo('/admin/site', { replace: true });
</script>

<template>
  <section class="app-page">
    <p class="muted">正在进入系统管理…</p>
  </section>
</template>
