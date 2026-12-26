import type { CalendarTaskItem, CalendarViewMode } from "@/types/calendar";

export const WEEKDAY_LABELS = ["一", "二", "三", "四", "五", "六", "日"] as const;
const WEEKDAY_NAMES = [
  "星期日",
  "星期一",
  "星期二",
  "星期三",
  "星期四",
  "星期五",
  "星期六",
] as const;

function pad2(n: number): string {
  return n < 10 ? `0${n}` : String(n);
}

/** Date → 本地自然日 `YYYY-MM-DD` */
export function formatDateKey(d: Date): string {
  return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`;
}

/** 当前本地自然日 */
export function todayKey(): string {
  return formatDateKey(new Date());
}

/** 解析 `YYYY-MM-DD` 为本地零点 Date；非法返回 null */
export function parseDateKey(key: string): Date | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(key);
  if (!m) return null;
  const y = Number(m[1]);
  const month = Number(m[2]);
  const day = Number(m[3]);
  const d = new Date(y, month - 1, day);
  if (
    d.getFullYear() !== y ||
    d.getMonth() !== month - 1 ||
    d.getDate() !== day
  ) {
    return null;
  }
  return d;
}

export function isValidDateKey(key: string): boolean {
  return parseDateKey(key) !== null;
}

/** 自然日加减天数（按本地日期运算，避免时区偏移） */
export function addDays(dateKey: string, days: number): string {
  const d = parseDateKey(dateKey);
  if (!d) return dateKey;
  d.setDate(d.getDate() + days);
  return formatDateKey(d);
}

/** 自然日加减月份，日期超出目标月天数时自动收敛到月末 */
export function addMonths(dateKey: string, months: number): string {
  const d = parseDateKey(dateKey);
  if (!d) return dateKey;
  const day = d.getDate();
  d.setDate(1);
  d.setMonth(d.getMonth() + months);
  const lastDay = new Date(d.getFullYear(), d.getMonth() + 1, 0).getDate();
  d.setDate(Math.min(day, lastDay));
  return formatDateKey(d);
}

/** 星期索引：0 = 周一 … 6 = 周日 */
export function mondayIndex(dateKey: string): number {
  const d = parseDateKey(dateKey);
  if (!d) return 0;
  return (d.getDay() + 6) % 7;
}

/** 所在周的周一 */
export function startOfWeek(dateKey: string): string {
  return addDays(dateKey, -mondayIndex(dateKey));
}

export interface DateRange {
  startDate: string;
  endDate: string;
}

/** 月视图范围：包含 1 号所在周的周一到 6 周后的周日（固定 42 天，跨月补齐） */
export function monthRange(dateKey: string): DateRange {
  const d = parseDateKey(dateKey);
  if (!d) return { startDate: dateKey, endDate: dateKey };
  const first = `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-01`;
  const startDate = startOfWeek(first);
  return { startDate, endDate: addDays(startDate, 41) };
}

export function weekRange(dateKey: string): DateRange {
  const startDate = startOfWeek(dateKey);
  return { startDate, endDate: addDays(startDate, 6) };
}

export function dayRange(dateKey: string): DateRange {
  return { startDate: dateKey, endDate: dateKey };
}

export function rangeForView(viewMode: CalendarViewMode, dateKey: string): DateRange {
  if (viewMode === "month") return monthRange(dateKey);
  if (viewMode === "week") return weekRange(dateKey);
  return dayRange(dateKey);
}

/** 枚举闭区间内每个自然日 */
export function eachDay(startDate: string, endDate: string): string[] {
  const result: string[] = [];
  let cur = startDate;
  let guard = 0;
  while (cur <= endDate && guard < 400) {
    result.push(cur);
    cur = addDays(cur, 1);
    guard += 1;
  }
  return result;
}

export function weekdayLabel(dateKey: string): string {
  const d = parseDateKey(dateKey);
  return d ? WEEKDAY_NAMES[d.getDay()] : "";
}

export function monthTitle(dateKey: string): string {
  const d = parseDateKey(dateKey);
  if (!d) return dateKey;
  return `${d.getFullYear()}年${d.getMonth() + 1}月`;
}

export function shortDate(dateKey: string): string {
  const d = parseDateKey(dateKey);
  if (!d) return dateKey;
  return `${d.getMonth() + 1}月${d.getDate()}日`;
}

export function shortDateWithWeekday(dateKey: string): string {
  const d = parseDateKey(dateKey);
  if (!d) return dateKey;
  return `${d.getMonth() + 1}月${d.getDate()}日 ${WEEKDAY_NAMES[d.getDay()]}`;
}

export function dateTitle(dateKey: string): string {
  const d = parseDateKey(dateKey);
  if (!d) return dateKey;
  return `${d.getFullYear()}年${d.getMonth() + 1}月${d.getDate()}日 ${WEEKDAY_NAMES[d.getDay()]}`;
}

export function weekRangeTitle(startDate: string, endDate: string): string {
  const s = parseDateKey(startDate);
  const e = parseDateKey(endDate);
  if (!s || !e) return `${startDate} – ${endDate}`;
  if (s.getFullYear() === e.getFullYear()) {
    return `${s.getFullYear()}年${s.getMonth() + 1}月${s.getDate()}日 – ${e.getMonth() + 1}月${e.getDate()}日`;
  }
  return `${s.getFullYear()}年${s.getMonth() + 1}月${s.getDate()}日 – ${e.getFullYear()}年${e.getMonth() + 1}月${e.getDate()}日`;
}

export function isDateInRange(dateKey: string, range: DateRange): boolean {
  return dateKey >= range.startDate && dateKey <= range.endDate;
}

export function rangesEqual(a: DateRange, b: DateRange): boolean {
  return a.startDate === b.startDate && a.endDate === b.endDate;
}

/** 任务条目是否属于“已完成”归属（按完成状态） */
export function isDoneItem(item: CalendarTaskItem): boolean {
  return item.task.status === 1;
}

/** 任务是否同时具备计划与截止标签 */
export function isScheduled(item: CalendarTaskItem): boolean {
  return item.isScheduled;
}

/** 本地毫秒时间戳对应的日期 key（用于展示完成时间等） */
export function timeToDateKey(ms: number): string {
  return formatDateKey(new Date(ms));
}

export function timeHm(ms: number): string {
  const d = new Date(ms);
  return `${pad2(d.getHours())}:${pad2(d.getMinutes())}`;
}

export function monthDayLabel(dateKey: string): string {
  const d = parseDateKey(dateKey);
  if (!d) return dateKey;
  return `${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`;
}
