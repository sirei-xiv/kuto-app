import { convertFileSrc, invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { open, save } from '@tauri-apps/plugin-dialog';
import type {
	ExportImageRequest,
	ExportResult,
	ModelDownloadProgress,
	ModelInfo,
	OutputFormat,
	ProcessImageRequest,
	ProcessImageResult
} from '$lib/types';

export const SUPPORTED_IMAGE_EXTENSIONS = ['png', 'jpg', 'jpeg', 'webp'] as const;

export function isTauriRuntime(): boolean {
	return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export function formatError(err: unknown): string {
	if (typeof err === 'string') return err;
	if (err instanceof Error) return err.message;
	if (err && typeof err === 'object' && 'message' in err) {
		const msg = (err as { message: unknown }).message;
		if (typeof msg === 'string') return msg;
	}
	return 'Une erreur inattendue est survenue.';
}

export function formatBytes(bytes: number): string {
	if (bytes <= 0) return '0 o';
	const units = ['o', 'Ko', 'Mo', 'Go'];
	const idx = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
	const value = bytes / Math.pow(1024, idx);
	const unit = units[idx] ?? 'o';
	return `${value.toFixed(idx === 0 ? 0 : 1)} ${unit}`;
}

export function getFileName(path: string): string {
	const normalized = path.replace(/\\/g, '/');
	const parts = normalized.split('/');
	return parts[parts.length - 1] ?? path;
}

export function getFileStem(path: string): string {
	const name = getFileName(path);
	const lastDot = name.lastIndexOf('.');
	return lastDot > 0 ? name.slice(0, lastDot) : name;
}

export function isSupportedImagePath(path: string): boolean {
	const lower = path.toLowerCase();
	return SUPPORTED_IMAGE_EXTENSIONS.some((ext) => lower.endsWith(`.${ext}`));
}

export function buildSuggestedExportName(
	sourcePath: string,
	suffix: string,
	format: OutputFormat
): string {
	const stem = getFileStem(sourcePath);
	return `${stem}${suffix}.${format}`;
}

export function toAssetUrl(filePath: string): string {
	if (!isTauriRuntime()) return filePath;
	return convertFileSrc(filePath);
}

export async function pickImageFile(): Promise<string | null> {
	if (!isTauriRuntime()) return null;
	const selected = await open({
		multiple: false,
		directory: false,
		title: 'Ouvrir une image',
		filters: [
			{
				name: 'Images (PNG, JPG, WebP)',
				extensions: [...SUPPORTED_IMAGE_EXTENSIONS]
			}
		]
	});
	if (typeof selected === 'string') return selected;
	return null;
}

export async function pickSaveImagePath(
	defaultName: string,
	format: OutputFormat
): Promise<string | null> {
	if (!isTauriRuntime()) return null;
	const formatLabel =
		format === 'png'
			? 'Image PNG'
			: format === 'webp'
				? 'Image WebP'
				: 'Image JPEG';

	const extensions = format === 'jpg' ? ['jpg', 'jpeg'] : [format];

	const selected = await save({
		title: 'Exporter l’image',
		defaultPath: defaultName,
		filters: [{ name: formatLabel, extensions }]
	});
	return typeof selected === 'string' ? selected : null;
}

export async function getModelsStatus(): Promise<ModelInfo[]> {
	return invoke<ModelInfo[]>('get_models_status');
}

export async function downloadModel(modelId: string): Promise<ModelInfo> {
	return invoke<ModelInfo>('download_model', { modelId });
}

export async function deleteModel(modelId: string): Promise<void> {
	return invoke<void>('delete_model', { modelId });
}

export async function processSingleImage(
	request: ProcessImageRequest
): Promise<ProcessImageResult> {
	return invoke<ProcessImageResult>('process_single_image', { request });
}

export async function exportImage(request: ExportImageRequest): Promise<ExportResult> {
	return invoke<ExportResult>('export_image', { request });
}

export async function onModelDownloadProgress(
	handler: (payload: ModelDownloadProgress) => void
): Promise<UnlistenFn> {
	return listen<ModelDownloadProgress>('model-download-progress', (event) => {
		handler(event.payload);
	});
}
