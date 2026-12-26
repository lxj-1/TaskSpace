<script setup lang="ts">
import { computed } from "vue";
import { useRoute } from "vue-router";

import MainLayout from "@/components/layout/MainLayout.vue";

const route = useRoute();
// 快速添加使用独立窗口（index.html#/quick-add），不渲染主界面布局
const isQuickAdd = computed(() => route.name === "quick-add");
</script>

<template>
  <RouterView v-if="isQuickAdd" />
  <MainLayout v-else />
</template>
