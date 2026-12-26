export interface ApiErrorInfo {
  code: string;
  message: string;
}

/** 将 Tauri invoke 抛出的错误统一为 { code, message } */
export function toApiError(err: unknown): ApiErrorInfo {
  if (typeof err === "string") {
    return { code: "ERROR", message: err };
  }
  if (err && typeof err === "object") {
    const e = err as Record<string, unknown>;
    if (typeof e.message === "string") {
      return {
        code: typeof e.code === "string" ? e.code : "ERROR",
        message: e.message,
      };
    }
  }
  return { code: "ERROR", message: String(err) };
}

export function errorMessage(err: unknown): string {
  return toApiError(err).message;
}
