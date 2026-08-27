//! Domain Types for Local Model Management

export type ModelCategory = 'asr' | 'llm' | 'vision' | 'embedding';

export type ModelStatus =
  | { status: 'not_installed' }
  | { status: 'installed'; details: { local_path: string; size_bytes: number } }
  | { status: 'downloading'; details: { percent: number; bytes_downloaded: number; total_bytes: number } }
  | { status: 'error'; details: string };

export interface ModelSpec {
  id: string;
  name: string;
  category: ModelCategory;
  description: string;
  size_mb: number;
  filename: string;
  download_url: string;
  is_active: boolean;
  status: ModelStatus;
}

export interface ModelDownloadProgress {
  model_id: string;
  percent: number;
  bytes_downloaded: number;
  total_bytes: number;
}
