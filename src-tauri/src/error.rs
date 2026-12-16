use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Erreur d'entrée/sortie : {0}")]
    Io(#[from] std::io::Error),

    #[error("Erreur réseau lors du téléchargement : {0}")]
    Network(#[from] reqwest::Error),

    #[error("Modèle IA introuvable : {0}")]
    ModelNotFound(String),

    #[error("Le modèle IA « {0} » n'est pas installé localement. Téléchargez-le dans l'onglet Modèles.")]
    ModelNotInstalled(String),

    #[error("Téléchargement déjà en cours pour le modèle « {0} ».")]
    DownloadInProgress(String),

    #[error("Paramètre invalide : {0}")]
    InvalidInput(String),

    #[error("Erreur de traitement d'image : {0}")]
    Image(String),

    #[error("Erreur d'inférence ONNX : {0}")]
    Inference(String),

    #[error("Erreur système Tauri : {0}")]
    Tauri(String),

    #[error("Traitement annulé par l'utilisateur.")]
    Cancelled,
}

impl From<tauri::Error> for AppError {
    fn from(err: tauri::Error) -> Self {
        Self::Tauri(err.to_string())
    }
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}
