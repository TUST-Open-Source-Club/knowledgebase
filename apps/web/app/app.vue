<script setup lang="ts">
  const site = await useSiteSettings();
  useHead(() => ({
    titleTemplate: (title?: string) =>
      title ? `${title} · ${site.value.site_name}` : site.value.site_name,
    link: [{ rel: 'icon', href: site.value.logo_url || '/icon/favicon.svg' }],
  }));
</script>

<template>
  <NuxtRouteAnnouncer />
  <NuxtLayout>
    <NuxtPage />
  </NuxtLayout>
</template>
