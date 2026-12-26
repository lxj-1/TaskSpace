import { invoke } from "@tauri-apps/api/core";
import type { SearchQuery, SearchResult } from "@/types/task";

export const searchApi = {
  searchTasks(input: SearchQuery): Promise<SearchResult[]> {
    return invoke<SearchResult[]>("search_tasks", { input });
  },
};
