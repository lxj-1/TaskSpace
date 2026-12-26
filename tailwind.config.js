const rgbVar = (name) => `rgb(var(${name}) / <alpha-value>)`;

/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{vue,js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        surface: {
          DEFAULT: rgbVar("--c-bg"),
          raised: rgbVar("--c-surface-raised"),
          muted: rgbVar("--c-surface-muted"),
        },
        overlay: rgbVar("--c-overlay"),
        accent: {
          DEFAULT: rgbVar("--c-accent"),
          hover: rgbVar("--c-accent-hover"),
          active: rgbVar("--c-accent-active"),
          soft: rgbVar("--c-accent-soft"),
          strong: rgbVar("--c-accent-strong"),
          fg: rgbVar("--c-accent-fg"),
        },
        // 中性色由 CSS 变量驱动，浅色/深色主题下语义一致（文字、边框、背景）。
        slate: {
          50: rgbVar("--c-slate-50"),
          100: rgbVar("--c-slate-100"),
          200: rgbVar("--c-slate-200"),
          300: rgbVar("--c-slate-300"),
          400: rgbVar("--c-slate-400"),
          500: rgbVar("--c-slate-500"),
          600: rgbVar("--c-slate-600"),
          700: rgbVar("--c-slate-700"),
          800: rgbVar("--c-slate-800"),
          900: rgbVar("--c-slate-900"),
        },
        // 状态语义色独立于用户强调色，深色主题下自动切换为可读色阶。
        emerald: {
          50: rgbVar("--c-emerald-50"),
          100: rgbVar("--c-emerald-100"),
          200: rgbVar("--c-emerald-200"),
          400: rgbVar("--c-emerald-400"),
          500: rgbVar("--c-emerald-500"),
          600: rgbVar("--c-emerald-600"),
          700: rgbVar("--c-emerald-700"),
        },
        amber: {
          50: rgbVar("--c-amber-50"),
          100: rgbVar("--c-amber-100"),
          200: rgbVar("--c-amber-200"),
          500: rgbVar("--c-amber-500"),
          600: rgbVar("--c-amber-600"),
          700: rgbVar("--c-amber-700"),
          800: rgbVar("--c-amber-800"),
          900: rgbVar("--c-amber-900"),
        },
        rose: {
          50: rgbVar("--c-rose-50"),
          200: rgbVar("--c-rose-200"),
          400: rgbVar("--c-rose-400"),
          500: rgbVar("--c-rose-500"),
          600: rgbVar("--c-rose-600"),
          700: rgbVar("--c-rose-700"),
        },
        violet: {
          50: rgbVar("--c-violet-50"),
          100: rgbVar("--c-violet-100"),
          200: rgbVar("--c-violet-200"),
          400: rgbVar("--c-violet-400"),
          500: rgbVar("--c-violet-500"),
          600: rgbVar("--c-violet-600"),
          700: rgbVar("--c-violet-700"),
        },
        sky: {
          50: rgbVar("--c-sky-50"),
          100: rgbVar("--c-sky-100"),
          400: rgbVar("--c-sky-400"),
          500: rgbVar("--c-sky-500"),
          600: rgbVar("--c-sky-600"),
          700: rgbVar("--c-sky-700"),
        },
      },
      fontFamily: {
        sans: [
          "Inter",
          "system-ui",
          "-apple-system",
          "Segoe UI",
          "PingFang SC",
          "Microsoft YaHei",
          "sans-serif",
        ],
      },
      boxShadow: {
        panel: "var(--shadow-panel)",
      },
    },
  },
  plugins: [],
};
