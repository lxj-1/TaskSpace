import { reactive } from "vue";

import { errorMessage } from "@/services/apiError";
import { settingsApi } from "@/services/settingsApi";
import { uiStore } from "@/stores/ui";
import type {
  AppearanceMode,
  AppearanceSettings,
  UpdateAppearanceInput,
} from "@/types/appearance";

export interface AccentPreset {
  id: string;
  name: string;
  color: string;
}

export const ACCENT_PRESETS: AccentPreset[] = [
  { id: "blue", name: "蓝色", color: "#3B82F6" },
  { id: "purple", name: "紫色", color: "#8B5CF6" },
  { id: "cyan", name: "青色", color: "#06B6D4" },
  { id: "green", name: "绿色", color: "#10B981" },
  { id: "orange", name: "橙色", color: "#F97316" },
  { id: "red", name: "红色", color: "#EF4444" },
];

export const DEFAULT_MODE: AppearanceMode = "system";
export const DEFAULT_ACCENT_COLOR = "#3B82F6";
export const APPEARANCE_CACHE_KEY = "taskspace.appearance";

export const MODE_OPTIONS: { value: AppearanceMode; label: string; icon: string }[] = [
  { value: "light", label: "浅色", icon: "sun" },
  { value: "dark", label: "深色", icon: "moon" },
  { value: "system", label: "跟随系统", icon: "monitor" },
];

type Rgb = [number, number, number];

const WHITE: Rgb = [255, 255, 255];
const INK: Rgb = [15, 23, 42];
const DARK_RAISED: Rgb = [20, 29, 47];

const HEX_RE = /^#[0-9a-fA-F]{6}$/;

function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function normalizeHexColor(value: string): string | null {
  const trimmed = value.trim();
  if (!HEX_RE.test(trimmed)) return null;
  return trimmed.toUpperCase();
}

function parseHex(hex: string): Rgb {
  const normalized = normalizeHexColor(hex) ?? DEFAULT_ACCENT_COLOR;
  return [
    parseInt(normalized.slice(1, 3), 16),
    parseInt(normalized.slice(3, 5), 16),
    parseInt(normalized.slice(5, 7), 16),
  ];
}

function toHex(c: Rgb): string {
  return (
    "#" +
    c
      .map((v) => Math.max(0, Math.min(255, Math.round(v))).toString(16).padStart(2, "0"))
      .join("")
      .toUpperCase()
  );
}

function mix(a: Rgb, b: Rgb, t: number): Rgb {
  return [
    a[0] + (b[0] - a[0]) * t,
    a[1] + (b[1] - a[1]) * t,
    a[2] + (b[2] - a[2]) * t,
  ];
}

function channelLuminance(v: number): number {
  const s = v / 255;
  return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
}

function relativeLuminance(c: Rgb): number {
  return (
    0.2126 * channelLuminance(c[0]) +
    0.7152 * channelLuminance(c[1]) +
    0.0722 * channelLuminance(c[2])
  );
}

function pickAccentForeground(c: Rgb): Rgb {
  // 亮色强调色（如橙 / 绿 / 青）使用深色文字，其余使用白色文字，保证对比度。
  return relativeLuminance(c) > 0.3 ? INK : WHITE;
}

function rgbVar(c: Rgb): string {
  return `${Math.round(c[0])} ${Math.round(c[1])} ${Math.round(c[2])}`;
}

interface AccentScale {
  accent: Rgb;
  hover: Rgb;
  active: Rgb;
  soft: Rgb;
  strong: Rgb;
  fg: Rgb;
}

/** 根据强调色生成适配浅色 / 深色主题的 hover / active / soft / strong 和前景色 */
export function buildAccentScale(accentHex: string, theme: "light" | "dark"): AccentScale {
  const base = parseHex(accentHex);
  if (theme === "dark") {
    const accent = mix(base, WHITE, 0.04);
    return {
      accent,
      hover: mix(base, WHITE, 0.16),
      active: mix(base, WHITE, 0.26),
      soft: mix(DARK_RAISED, base, 0.18),
      strong: mix(base, WHITE, 0.38),
      fg: pickAccentForeground(accent),
    };
  }
  return {
    accent: base,
    hover: mix(base, INK, 0.1),
    active: mix(base, INK, 0.2),
    soft: mix(WHITE, base, 0.1),
    strong: mix(base, INK, 0.18),
    fg: pickAccentForeground(base),
  };
}

const state = reactive({
  mode: DEFAULT_MODE as AppearanceMode,
  accentColor: DEFAULT_ACCENT_COLOR,
  systemDark: false,
  resolvedTheme: "light" as "light" | "dark",
  ready: false,
});

function detectSystemDark(): boolean {
  if (typeof window === "undefined" || !window.matchMedia) return false;
  return window.matchMedia("(prefers-color-scheme: dark)").matches;
}

function resolveTheme(): "light" | "dark" {
  if (state.mode === "system") return state.systemDark ? "dark" : "light";
  return state.mode;
}

function applyAccentVars(theme: "light" | "dark"): void {
  if (typeof document === "undefined") return;
  const scale = buildAccentScale(state.accentColor, theme);
  const root = document.documentElement;
  root.style.setProperty("--c-accent", rgbVar(scale.accent));
  root.style.setProperty("--c-accent-hover", rgbVar(scale.hover));
  root.style.setProperty("--c-accent-active", rgbVar(scale.active));
  root.style.setProperty("--c-accent-soft", rgbVar(scale.soft));
  root.style.setProperty("--c-accent-strong", rgbVar(scale.strong));
  root.style.setProperty("--c-accent-fg", rgbVar(scale.fg));
}

function applyTheme(): void {
  if (typeof document === "undefined") return;
  const theme = resolveTheme();
  state.resolvedTheme = theme;
  document.documentElement.dataset.theme = theme;
  applyAccentVars(theme);
}

function writeCache(): void {
  try {
    const payload: AppearanceSettings = {
      mode: state.mode,
      accentColor: state.accentColor,
    };
    localStorage.setItem(APPEARANCE_CACHE_KEY, JSON.stringify(payload));
  } catch {
    // localStorage 不可用时忽略
  }
}

function readCache(): AppearanceSettings | null {
  try {
    const raw = localStorage.getItem(APPEARANCE_CACHE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as Partial<AppearanceSettings>;
    const mode: AppearanceMode =
      parsed.mode === "light" || parsed.mode === "dark" || parsed.mode === "system"
        ? parsed.mode
        : DEFAULT_MODE;
    const accentColor =
      typeof parsed.accentColor === "string"
        ? (normalizeHexColor(parsed.accentColor) ?? DEFAULT_ACCENT_COLOR)
        : DEFAULT_ACCENT_COLOR;
    return { mode, accentColor };
  } catch {
    return null;
  }
}

let systemBound = false;

function bindSystemThemeListener(): void {
  if (systemBound || typeof window === "undefined" || !window.matchMedia) return;
  systemBound = true;
  const mq = window.matchMedia("(prefers-color-scheme: dark)");
  const handler = (event: MediaQueryListEvent) => {
    state.systemDark = event.matches;
    if (state.mode === "system") applyTheme();
  };
  if (typeof mq.addEventListener === "function") {
    mq.addEventListener("change", handler);
  } else if (typeof (mq as MediaQueryList).addListener === "function") {
    mq.addListener(handler);
  }

  // Tauri 窗口主题事件兜底（WebView 未同步 prefers-color-scheme 时）
  if (isTauriRuntime()) {
    void import("@tauri-apps/api/window")
      .then(({ getCurrentWindow }) => {
        const win = getCurrentWindow();
        const unlisten = win.onThemeChanged(({ payload }) => {
          state.systemDark = payload === "dark";
          if (state.mode === "system") applyTheme();
        });
        void unlisten.catch(() => {});
      })
      .catch(() => {});
  }
}

/** 启动时加载已保存的外观设置并即时应用（在挂载前调用，避免界面闪烁） */
async function init(): Promise<void> {
  const cached = readCache();
  if (cached) {
    state.mode = cached.mode;
    state.accentColor = cached.accentColor;
  }
  state.systemDark = detectSystemDark();
  applyTheme();
  bindSystemThemeListener();

  if (isTauriRuntime()) {
    try {
      const settings = await settingsApi.get();
      state.mode = settings.appearance.mode;
      state.accentColor = settings.appearance.accentColor;
      writeCache();
      applyTheme();
    } catch (err) {
      console.error("读取外观设置失败，使用默认值", err);
    }
  }
  state.ready = true;
}

async function persist(input: UpdateAppearanceInput): Promise<boolean> {
  const normalizedAccent =
    normalizeHexColor(input.accentColor) ?? state.accentColor;
  const next: UpdateAppearanceInput = {
    mode: input.mode,
    accentColor: normalizedAccent,
  };
  const prev: AppearanceSettings = {
    mode: state.mode,
    accentColor: state.accentColor,
  };

  // 即时预览
  state.mode = next.mode;
  state.accentColor = next.accentColor;
  applyTheme();
  writeCache();

  if (!isTauriRuntime()) return true;
  try {
    const saved = await settingsApi.updateAppearance(next);
    state.mode = saved.appearance.mode;
    state.accentColor = saved.appearance.accentColor;
    applyTheme();
    writeCache();
    return true;
  } catch (err) {
    // 持久化失败时回滚到原设置
    state.mode = prev.mode;
    state.accentColor = prev.accentColor;
    applyTheme();
    writeCache();
    uiStore.toast.error(errorMessage(err));
    return false;
  }
}

async function setMode(mode: AppearanceMode): Promise<boolean> {
  if (state.mode === mode) return true;
  return persist({ mode, accentColor: state.accentColor });
}

async function setAccentColor(color: string): Promise<boolean> {
  const normalized = normalizeHexColor(color);
  if (!normalized) {
    uiStore.toast.error("请输入 #RRGGBB 格式的颜色值");
    return false;
  }
  if (state.accentColor === normalized) return true;
  return persist({ mode: state.mode, accentColor: normalized });
}

async function resetDefaults(): Promise<boolean> {
  return persist({ mode: DEFAULT_MODE, accentColor: DEFAULT_ACCENT_COLOR });
}

function isPresetActive(color: string): boolean {
  return normalizeHexColor(color) === state.accentColor;
}

function isDefault(): boolean {
  return state.mode === DEFAULT_MODE && state.accentColor === DEFAULT_ACCENT_COLOR;
}

export const appearanceStore = {
  state,
  init,
  applyTheme,
  setMode,
  setAccentColor,
  resetDefaults,
  isPresetActive,
  isDefault,
};

export { toHex };
