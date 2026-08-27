//! Context Domain Types for Frontend Projections

export interface AppInfo {
  process_name: String;
  executable_path?: string;
  process_id: number;
  window_class?: string;
  window_title?: string;
}

export interface WorkspaceInfo {
  root_path: string;
  project_name: string;
  git_branch?: string;
  is_git_repo: boolean;
}

export interface ContextSnapshot {
  id: string;
  foreground_app?: AppInfo;
  window_title?: string;
  workspace?: WorkspaceInfo;
  selected_text?: string;
  screen_thumbnail_base64?: string;
  captured_at_utc: string;
  ttl_seconds: number;
}
