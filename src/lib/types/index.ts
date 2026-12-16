export type AppTab = 'remover' | 'optimizer' | 'batch' | 'models';

export type PreviewBg = 'checkerboard' | 'white' | 'black';

export type OutputFormat = 'png' | 'webp' | 'jpg';

export type RemovalMode = 'ai' | 'solid_bg';

export type ToastKind = 'success' | 'error' | 'info';

export interface ToastMessage {
	id: string;
	kind: ToastKind;
	title: string;
	description?: string;
}

export interface ModelInfo {
	id: string;
	name: string;
	description: string;
	size_mb: number;
	installed: boolean;
	file_path: string | null;
	input_size: number;
	recommended: boolean;
}

export interface ModelDownloadProgress {
	model_id: string;
	downloaded_bytes: number;
	total_bytes: number;
	percent: number;
}

export interface ProcessImageRequest {
	input_path: string;
	remove_background: boolean;
	removal_mode?: RemovalMode;
	model_id: string;
	mask_sharpness?: number;
	edge_erode?: number;
	bg_color?: string | null;
	tolerance?: number;
	smoothness?: number;
	remove_inner_holes?: boolean;
	decontaminate_edges?: boolean;
	auto_trim: boolean;
	alpha_threshold: number;
	padding: number;
	max_width: number | null;
}

export interface ProcessImageResult {
	preview_path: string;
	width: number;
	height: number;
	original_width: number;
	original_height: number;
	original_bytes: number;
	estimated_bytes: number;
	duration_ms: number;
}

export interface ExportImageRequest {
	source_path: string;
	output_path: string;
	format: OutputFormat;
	quality: number;
	background_hex: string;
	max_width: number | null;
}

export interface ExportResult {
	output_path: string;
	size_bytes: number;
	width: number;
	height: number;
}

export interface BatchRequest {
	input_paths: string[];
	output_dir: string;
	suffix: string;
	remove_background: boolean;
	removal_mode?: RemovalMode;
	model_id: string;
	mask_sharpness?: number;
	edge_erode?: number;
	bg_color?: string | null;
	tolerance?: number;
	smoothness?: number;
	remove_inner_holes?: boolean;
	decontaminate_edges?: boolean;
	auto_trim: boolean;
	alpha_threshold: number;
	padding: number;
	format: OutputFormat;
	quality: number;
	background_hex: string;
	max_width: number | null;
}

export interface BatchProgress {
	current_file: string;
	index: number;
	total: number;
	success: boolean;
	error: string | null;
	saved_bytes: number;
}

export interface BatchFileError {
	file: string;
	message: string;
}

export interface BatchSummary {
	processed: number;
	failed: number;
	cancelled: boolean;
	total_saved_bytes: number;
	errors: BatchFileError[];
}
