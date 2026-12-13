use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{path}を読み込めません: {source}")]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("{path}を正規化できません: {source}")]
    Canonicalize {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("{path}のTOMLが不正です: {source}")]
    Toml {
        path: PathBuf,
        source: toml::de::Error,
    },

    #[error("{path}のJSONが不正です: {source}")]
    Json {
        path: PathBuf,
        source: serde_json::Error,
    },

    #[error("プロファイルが不正です: {0}")]
    InvalidProfile(String),

    #[error("状態指定が不正です: {0}")]
    InvalidState(String),

    #[error("操作`{0}`が見つかりません")]
    UnknownOperation(String),

    #[error("メッセージ`{0}`が見つかりません")]
    UnknownMessage(String),

    #[error("エンコーディング`{0}`が見つかりません")]
    UnknownEncoding(String),

    #[error("状態モデル`{0}`が見つかりません")]
    UnknownStateModel(String),

    #[error("{path}へ書き込めません: {source}")]
    Write {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("標準出力への書き込みに失敗しました: {0}")]
    Console(#[from] std::io::Error),

    #[error("bto-irバックエンドの設定が不正です: {0}")]
    InvalidBackend(String),

    #[error("バックエンド`{program}`を起動できません: {source}")]
    BackendSpawn {
        program: PathBuf,
        source: std::io::Error,
    },

    #[error("バックエンド`{program}`への入力に失敗しました: {source}")]
    BackendStdin {
        program: PathBuf,
        source: std::io::Error,
    },

    #[error("バックエンド`{program}`の終了待ちに失敗しました: {source}")]
    BackendWait {
        program: PathBuf,
        source: std::io::Error,
    },

    #[error("バックエンド`{program}`が失敗しました（{status}）: {diagnostic}")]
    BackendFailed {
        program: PathBuf,
        status: String,
        diagnostic: String,
    },

    #[error("タイミングJSONを生成できません: {0}")]
    Serialize(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
