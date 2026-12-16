import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { ModelDownloadProgress, ModelInfo } from '$lib/types';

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

export async function getModelsStatus(): Promise<ModelInfo[]> {
	return invoke<ModelInfo[]>('get_models_status');
}

export async function downloadModel(modelId: string): Promise<ModelInfo> {
	return invoke<ModelInfo>('download_model', { modelId });
}

export async function deleteModel(modelId: string): Promise<void> {
	return invoke<void>('delete_model', { modelId });
}

export async function onModelDownloadProgress(
	handler: (payload: ModelDownloadProgress) => void
): Promise<UnlistenFn> {
	return listen<ModelDownloadProgress>('model-download-progress', (event) => {
		handler(event.payload);
	});
}
