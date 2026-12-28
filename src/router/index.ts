import { createRouter, createWebHashHistory } from "vue-router";

const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: "/", redirect: "/todo" },
    {
      path: "/todo",
      name: "todo",
      component: () => import("@/pages/TodoPage.vue"),
      meta: { title: "待办" },
    },
    {
      path: "/groups",
      name: "groups",
      component: () => import("@/pages/GroupPage.vue"),
      meta: { title: "事项" },
    },
    {
      path: "/groups/:id",
      name: "group-detail",
      component: () => import("@/pages/GroupDetailPage.vue"),
      meta: { title: "事项详情" },
    },
    {
      path: "/calendar",
      name: "calendar",
      component: () => import("@/pages/CalendarPage.vue"),
      meta: { title: "日历" },
    },
    {
      path: "/history",
      name: "history",
      component: () => import("@/pages/HistoryPage.vue"),
      meta: { title: "已完成" },
    },
    {
      path: "/terminated",
      name: "terminated",
      component: () => import("@/pages/TerminatedPage.vue"),
      meta: { title: "已终止" },
    },
    {
      path: "/search",
      name: "search",
      component: () => import("@/pages/SearchPage.vue"),
      meta: { title: "搜索" },
    },
    {
      path: "/templates",
      name: "templates",
      component: () => import("@/pages/TemplatePage.vue"),
      meta: { title: "模板" },
    },
    {
      path: "/settings",
      name: "settings",
      component: () => import("@/pages/SettingsPage.vue"),
      meta: { title: "设置" },
    },
    {
      path: "/quick-add",
      name: "quick-add",
      component: () => import("@/pages/QuickAddPage.vue"),
      meta: { title: "快速添加" },
    },
    { path: "/:pathMatch(.*)*", redirect: "/todo" },
  ],
});

export default router;
