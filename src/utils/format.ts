function pad(n: number): string {
  return n < 10 ? `0${n}` : String(n);
}

/** 将 UTC 毫秒时间戳格式化为本地时间 `YYYY-MM-DD HH:mm` */
export function formatDateTime(ms: number | null | undefined): string {
  if (ms == null) return "";
  const d = new Date(ms);
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

/** 同年省略年份：`MM-DD HH:mm` */
export function formatShortDateTime(ms: number | null | undefined): string {
  if (ms == null) return "";
  const d = new Date(ms);
  const now = new Date();
  if (d.getFullYear() === now.getFullYear()) {
    return `${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
  }
  return formatDateTime(ms);
}

/** 转换为 `<input type="datetime-local">` 的本地时间字符串 */
export function toDateTimeLocal(ms: number | null | undefined): string {
  if (ms == null) return "";
  const d = new Date(ms);
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

/** 解析 datetime-local 输入为 UTC 毫秒时间戳；空字符串返回 null */
export function fromDateTimeLocal(value: string): number | null {
  if (!value) return null;
  const ms = new Date(value).getTime();
  if (Number.isNaN(ms)) return null;
  return ms;
}

export function isOverdue(dueAt: number | null | undefined, now: number = Date.now()): boolean {
  return dueAt != null && dueAt < now;
}

function startOfDay(date: Date): number {
  return new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();
}

export interface DueLabel {
  text: string;
  overdue: boolean;
}

/** 截止时间的友好展示（逾期 / 今天 / 明天 / 具体日期） */
export function dueLabel(dueAt: number, now: number = Date.now()): DueLabel {
  const day = 86_400_000;
  if (dueAt < now) {
    const diff = now - dueAt;
    let text: string;
    if (diff < 60_000) text = "刚刚逾期";
    else if (diff < 3_600_000) text = `逾期 ${Math.floor(diff / 60_000)} 分钟`;
    else if (diff < day) text = `逾期 ${Math.floor(diff / 3_600_000)} 小时`;
    else text = `逾期 ${Math.floor(diff / day)} 天`;
    return { text, overdue: true };
  }
  const d = new Date(dueAt);
  const nowDate = new Date(now);
  const days = Math.round((startOfDay(d) - startOfDay(nowDate)) / day);
  const hm = `${pad(d.getHours())}:${pad(d.getMinutes())}`;
  if (days === 0) return { text: `今天 ${hm}`, overdue: false };
  if (days === 1) return { text: `明天 ${hm}`, overdue: false };
  if (d.getFullYear() === nowDate.getFullYear()) {
    return { text: `${d.getMonth() + 1}月${d.getDate()}日 ${hm}`, overdue: false };
  }
  return { text: formatDateTime(dueAt), overdue: false };
}

export function initialOf(name: string): string {
  const trimmed = name.trim();
  return trimmed ? trimmed.charAt(0).toUpperCase() : "?";
}

/** 拼接目录与子项（保留目录原有的分隔符风格） */
export function joinPath(dir: string, child: string): string {
  const trimmed = dir.replace(/[\\/]+$/, "");
  const sep = trimmed.includes("\\") ? "\\" : "/";
  return `${trimmed}${sep}${child}`;
}

/** 将名称转换为安全的文件名片段 */
export function sanitizeFileName(name: string): string {
  const cleaned = name
    .replace(/[<>:"/\\|?*\u0000-\u001f]/g, "_")
    .trim()
    .replace(/[.\s]+$/, "");
  return cleaned || "workspace";
}
