use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
pub struct Config {
    pub symbol_servers: SymbolServers,
    #[serde(default)]
    pub worker_threads: WorkerThreads,
    pub cache: Cache,
    #[serde(default)]
    pub symbolicate: Symbolicate,
}

#[derive(Debug, Default, Deserialize)]
pub struct Cache {
    #[serde(default)]
    pub fs_size_limit_gb: CacheSizeLimit,
    pub directory: std::path::PathBuf,
}

#[derive(Copy, Clone, Debug, Default, Deserialize)]
pub enum CacheSizeLimit {
    #[default]
    #[serde(rename = "none")]
    None,
    #[serde(untagged)]
    Limit(u64),
}

impl CacheSizeLimit {
    pub fn limit(self) -> Option<u64> {
        match self {
            Self::None => None,
            Self::Limit(n) => Some(n),
        }
    }

    pub fn limit_bytes(self) -> Option<u64> {
        self.limit().map(|n| n * 1_000_000_000)
    }
}

#[derive(Copy, Clone, Debug, Default, Deserialize)]
pub enum WorkerThreads {
    #[default]
    #[serde(rename = "auto")]
    Auto,
    #[serde(untagged)]
    Exact(usize),
}

const fn default_concurrent_downloads() -> usize {
    4
}

#[derive(Clone, Debug, Deserialize)]
pub struct SymbolServers {
    #[serde(default)]
    pub breakpad: Vec<String>,
    #[serde(default)]
    pub windows: Vec<String>,
    #[serde(default = "default_concurrent_downloads")]
    pub concurrency: usize,
}

impl Default for SymbolServers {
    fn default() -> Self {
        Self {
            breakpad: vec![],
            windows: vec![],
            concurrency: default_concurrent_downloads(),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Symbolicate {
    #[serde(default)]
    pub only_crashing_thread: bool,
    #[serde(default)]
    pub frame_limit: FrameLimit,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub enum FrameLimit {
    #[serde(rename = "none")]
    None,
    #[serde(untagged)]
    Top(usize),
    #[serde(untagged)]
    TopAndBottom { top: usize, bottom: usize },
}

impl Default for FrameLimit {
    fn default() -> Self {
        FrameLimit::TopAndBottom {
            top: 50,
            bottom: 50,
        }
    }
}
