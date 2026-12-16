# Kuto (v1) — Spécification Technique

**Éditeur :** Katorz Lab  
**Produit :** Kuto (`com.katorzlab.kuto`)  
**Slogan :** Boîte à outils locale · Zéro cloud

---

## 1. Vision & Principes Directeurs

**Kuto** est une application desktop multiplateforme (Windows, Linux, macOS), **100 % locale et respectueuse de la vie privée**, conçue comme une boîte à outils modulaire.

- **v1 :** Détourage d'images par IA locale (ONNX Runtime CPU), finition de logos (Auto-Trim + Padding), conversion/compression d'images et traitement par lots annulable.
- **Évolutivité (v2+) :** Architecture modulaire par vues (`src/lib/components/views/`) et modules Rust (`src-tauri/src/engine/`, `commands/`) prête à accueillir de futurs outils locaux (ex. modules PDF).
- **Local-First strict :** Aucun serveur distant, aucun Docker, aucun runtime Python embarqué. Internet est utilisé uniquement à la demande pour télécharger les modèles `.onnx` dans `app_data_dir()/models/`.
- **Cible matérielle :** Fluide et léger sur un PC portable standard sans GPU dédié (Intel i5, 16 Go RAM).

---

## 2. Stack Technique Verrouillée

### Frontend (`src/`)
- **Framework :** SvelteKit + Svelte 5 (Runes `$state`, `$derived`, `$effect`) + TypeScript strict (zéro `any`).
- **Mode SPA :** `@sveltejs/adapter-static` (`fallback: 'index.html'`, `export const ssr = false;` dans `src/routes/+layout.ts`).
- **Style :** Tailwind CSS pur (palette *Utility Minimalist* sombre `#09090B` / `#18181B`, accents Kuto `#00D1B2` et `#00D8FF`).
- **Icônes :** `lucide-svelte`.
- **Intégration Desktop :** `@tauri-apps/api`, `@tauri-apps/plugin-dialog`, `@tauri-apps/plugin-fs`.

### Backend (`src-tauri/`)
- **Framework Desktop :** Tauri 2 (`capabilities/default.json` configuré pour `dialog` et `fs`).
- **Inférence IA :** `ort` (ONNX Runtime CPU).
- **Traitement d'images :** `image` (`png`, `jpeg`, `webp`) + `ndarray`.
- **Téléchargement asynchrone :** `reqwest` (`stream`, `rustls-tls`) + `futures-util` + `tokio`.
- **Erreurs & IPC :** `serde`, `serde_json`, `thiserror`.

---

## 3. Architecture du Dépôt

```text
kuto-app/
├── .gitignore
├── SPEC.md
├── package.json
├── svelte.config.js
├── assets/
│   └── branding/                    # Identité visuelle Kuto (logos, icône source, bannière)
├── static/
│   └── kuto-icon.svg                # Emblème vectoriel Kuto
├── src/
│   ├── app.css                      # Tailwind + tokens Kuto + damier transparence
│   ├── lib/
│   │   ├── api/tauri.ts             # Wrappers typés invoke() & listen()
│   │   ├── types/index.ts           # Interfaces TS miroirs des structs Rust
│   │   ├── stores/appState.svelte.ts# État global (modèles, onglet actif, toasts)
│   │   └── components/
│   │       ├── layout/              # KutoLogo, Sidebar, ToastContainer
│   │       ├── workspace/           # Dropzone, CompareSlider, BgSwitcher
│   │       └── views/               # RemoverView, OptimizerView, BatchView, ModelsView
│   └── routes/
│       ├── +layout.ts               # ssr = false
│       ├── +layout.svelte
│       └── +page.svelte
└── src-tauri/
    ├── Cargo.toml
    ├── tauri.conf.json
    ├── icons/
    ├── capabilities/default.json
    └── src/
        ├── main.rs
        ├── lib.rs
        ├── error.rs
        ├── state.rs
        ├── models/                  # Registre ONNX, détection disque, téléchargement streamé
        ├── engine/                  # Inférence ONNX (session cachée) & traitement d'images
        └── commands/                # Commandes Tauri IPC (models, image, batch)
```

---

## 4. Modules Fonctionnels (v1)

1. **Gestionnaire de Modèles IA (`ModelsView`) :**
   - Stockage dans `app.path().app_data_dir()/models/`.
   - `silueta` (~43 Mo, `[1, 3, 320, 320]`, normalisation ImageNet) — défaut rapide pour logos & objets.
   - `isnet-general-use` (~170 Mo, `[1, 3, 1024, 1024]`, normalisation `(px/255 - 0.5) / 1.0`) — haute précision photos & cheveux.
   - Téléchargement atomique via `*.onnx.part` -> renommage vers `*.onnx`, progression en temps réel (`model-download-progress`), suppression locale.
2. **Détourage IA (`RemoverView`) :**
   - Import natif drag-and-drop Tauri 2 + boîte de dialogue fichier (`PNG`, `JPG`, `JPEG`, `WebP`).
   - Session `ort::Session` mise en cache dans `AppState`, inférence sur thread bloquant (`tokio::task::spawn_blocking`).
   - Aperçu interactif Avant/Après (`CompareSlider`), sélecteur de fond (`Damier`, `Blanc`, `Noir`), métadonnées (px, ms, poids).
3. **Finition Logo (Auto-Trim + Padding) :**
   - Rognage automatique autour des pixels où `alpha > 10` (seuil configurable) + marge uniforme `0..128 px`.
4. **Export Studio & Optimiseur (`OptimizerView` + Export) :**
   - Export `PNG`, `WebP` (qualité `1..100`), `JPG` (qualité `1..100`, couleur de fond personnalisable).
   - Redimensionnement optionnel par largeur maximale (`max_width`) sans jamais agrandir.
5. **Mode Batch (`BatchView`) :**
   - Sélection multi-fichiers ou dossier, pipeline configurable (avec ou sans IA), progression par événement `batch-progress`, annulation immédiate via `AtomicBool`.

---

## 5. Contrat IPC Tauri

### Commandes (`invoke`)
- `get_models_status() -> Vec<ModelInfo>`
- `download_model(model_id: String, window: Window) -> ModelInfo`
- `delete_model(model_id: String) -> ()`
- `process_single_image(request: ProcessImageRequest) -> ProcessImageResult`
- `export_image(request: ExportImageRequest) -> ExportResult`
- `run_batch(request: BatchRequest, window: Window) -> BatchSummary`
- `cancel_batch() -> ()`

### Événements (`listen`)
- `model-download-progress`: `{ model_id, downloaded_bytes, total_bytes, percent }`
- `batch-progress`: `{ current_file, index, total, success, error, saved_bytes }`

---

## 6. Direction Artistique

- **Fond principal :** `#09090B` (`bg-zinc-950`)
- **Panneaux / Sidebar / Inspecteur :** `#18181B` (`bg-zinc-900`) avec bordures `border-zinc-800`
- **Accent primaire :** `#00D1B2` (`--color-kuto-teal`)
- **Accent secondaire :** `#00D8FF` (`--color-kuto-cyan`)
- **Texte :** `#F4F4F5` (`text-zinc-100`), secondaire `#A1A1AA` (`text-zinc-400`)
- **Données techniques :** police monospace (`font-mono text-xs`)
