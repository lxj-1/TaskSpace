/** 未命名事项的展示占位文案（仅展示层使用，不写入数据库） */
export const UNNAMED_GROUP_LABEL = "未命名事项";

/**
 * 事项展示名称：未命名事项返回占位文案，其余返回真实名称。
 * 未命名状态的判定以 isUnnamed 为准，空名称也视为未命名。
 */
export function groupDisplayName(group: {
  name: string;
  isUnnamed?: boolean;
}): string {
  if (group.isUnnamed || !group.name.trim()) return UNNAMED_GROUP_LABEL;
  return group.name;
}
