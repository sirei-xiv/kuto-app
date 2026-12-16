import type { UnlistenFn } from '@tauri-apps/api/event';
import {
	deleteModel,
	downloadModel,
	formatError,
	getModelsStatus,
	isTauriRuntime,
	onModelDownloadProgress
} from '$lib/api/tauri';
import type { AppTab, ModelDownloadProgress, ModelInfo, ToastKind, ToastMessage } from '$lib/types';

const FALLBACK_MODELS: ModelInfo[] = [
	{
		id: 'silueta',
		name: 'Silueta',
		description: 'Modèle rapide et léger, idéal pour logos, icônes, produits et objets nets sur CPU.',
		size_mb: 43.0,
		installed: false,
		file_path: null,
		input_size: 320,
		recommended: true
	},
	{
		id: 'isnet-general-use',
		name: 'ISNet General Use',
		description: 'Haute précision (1024 px) pour photos complexes, portraits, cheveux et contours fins.',
		size_mb: 170.0,
		installed: false,
		file_path: null,
		input_size: 1024,
		recommended: false
	}
];

class AppStateStore {
	activeTab = $state<AppTab>('remover');
	models = $state<ModelInfo[]>([]);
	modelsLoading = $state<boolean>(false);
	activeModelId = $state<string>('silueta');
	downloads = $state<Record<string, ModelDownloadProgress>>({});
	toasts = $state<ToastMessage[]>([]);

	private unlistenProgress: UnlistenFn | null = null;
	private initialized = false;

	installedModels = $derived(this.models.filter((m) => m.installed));
	hasAnyModel = $derived(this.installedModels.length > 0);
	activeModel = $derived(
		this.models.find((m) => m.id === this.activeModelId && m.installed) ??
			this.installedModels[0] ??
			null
	);
	isAnyDownloading = $derived(Object.keys(this.downloads).length > 0);

	setTab(tab: AppTab): void {
		this.activeTab = tab;
	}

	setActiveModel(modelId: string): void {
		const target = this.models.find((m) => m.id === modelId && m.installed);
		if (target) {
			this.activeModelId = target.id;
			this.addToast('info', `Modèle actif : ${target.name}`);
		}
	}

	addToast(kind: ToastKind, title: string, description?: string, durationMs = 4200): void {
		const id = `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
		this.toasts = [...this.toasts, { id, kind, title, description }];

		if (durationMs > 0) {
			setTimeout(() => {
				this.dismissToast(id);
			}, durationMs);
		}
	}

	dismissToast(id: string): void {
		this.toasts = this.toasts.filter((t) => t.id !== id);
	}

	async init(): Promise<void> {
		if (this.initialized) return;
		this.initialized = true;

		if (isTauriRuntime()) {
			try {
				this.unlistenProgress = await onModelDownloadProgress((progress) => {
					this.downloads = {
						...this.downloads,
						[progress.model_id]: progress
					};
				});
			} catch (err) {
				this.addToast('error', 'Écoute des événements impossible', formatError(err));
			}
		}

		await this.refreshModels();
	}

	destroy(): void {
		if (this.unlistenProgress) {
			this.unlistenProgress();
			this.unlistenProgress = null;
		}
		this.initialized = false;
	}

	async refreshModels(): Promise<void> {
		this.modelsLoading = true;
		try {
			if (!isTauriRuntime()) {
				this.models = FALLBACK_MODELS;
				return;
			}

			const list = await getModelsStatus();
			this.models = list;

			const currentInstalled = list.find((m) => m.id === this.activeModelId && m.installed);
			if (!currentInstalled) {
				const preferred = list.find((m) => m.installed && m.recommended) ?? list.find((m) => m.installed);
				if (preferred) {
					this.activeModelId = preferred.id;
				}
			}
		} catch (err) {
			this.addToast('error', 'Impossible de lire les modèles locaux', formatError(err));
		} finally {
			this.modelsLoading = false;
		}
	}

	async startDownload(modelId: string): Promise<void> {
		if (this.downloads[modelId]) return;

		if (!isTauriRuntime()) {
			this.addToast(
				'error',
				'Environnement Tauri requis',
				'Lancez l’application via « npm run tauri dev » pour télécharger les modèles ONNX.'
			);
			return;
		}

		const target = this.models.find((m) => m.id === modelId);
		const expectedBytes = Math.round((target?.size_mb ?? 43) * 1024 * 1024);

		this.downloads = {
			...this.downloads,
			[modelId]: {
				model_id: modelId,
				downloaded_bytes: 0,
				total_bytes: expectedBytes,
				percent: 0
			}
		};

		try {
			const updated = await downloadModel(modelId);
			await this.refreshModels();
			if (!this.activeModel || this.activeModelId === updated.id) {
				this.activeModelId = updated.id;
			}
			this.addToast(
				'success',
				`Modèle ${updated.name} prêt hors ligne`,
				`${updated.size_mb.toFixed(1)} Mo enregistrés localement.`
			);
		} catch (err) {
			this.addToast('error', `Échec du téléchargement (${modelId})`, formatError(err), 6500);
		} finally {
			const next = { ...this.downloads };
			delete next[modelId];
			this.downloads = next;
		}
	}

	async removeModel(modelId: string): Promise<void> {
		if (!isTauriRuntime()) return;

		try {
			await deleteModel(modelId);
			await this.refreshModels();
			this.addToast('info', 'Modèle supprimé', `Les fichiers locaux de « ${modelId} » ont été libérés.`);
		} catch (err) {
			this.addToast('error', 'Échec de la suppression', formatError(err));
		}
	}
}

export const appState = new AppStateStore();
