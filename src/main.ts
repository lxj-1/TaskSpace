import { createApp } from "vue";
import App from "./App.vue";
import router from "./router";
import "./assets/main.css";
import { appearanceStore } from "./stores/appearance";

async function bootstrap(): Promise<void> {
  // 先加载并应用已保存的外观设置，再挂载主界面，避免主题闪烁。
  await appearanceStore.init();
  createApp(App).use(router).mount("#app");
}

void bootstrap();
