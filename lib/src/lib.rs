pub use config::Config;
pub use status::Status;
use std::sync::Arc;
use symbolicator::Symbolicator;

pub mod config;
mod input;
pub mod status;
mod symbolicator;

const APP_USER_AGENT: &str = "symbolicate-stacks/1.0";

pub struct SymbolicateStacks {
    pub status: Arc<Status>,
    symbolicator: Symbolicator,
}

impl SymbolicateStacks {
    pub fn new(config: Config) -> anyhow::Result<Self> {
        let status = Arc::new(Status::new(&config));
        let symbolicator = Symbolicator::new(&config, &status)?;
        Ok(Self {
            status,
            symbolicator,
        })
    }

    pub async fn symbolicate(&self, input: String) -> anyhow::Result<String> {
        self.status.pings.inc_total();
        let symbolicated_frames = self.symbolicator.symbolicate(input);

        self.status.pings.inc_symbolicating();
        let result = symbolicated_frames.await;
        self.status.pings.dec_symbolicating();
        let output = match result {
            Err(e) => {
                log::error!("failed to get symbolicated frames: {e:#}");
                "".into()
            }
            Ok(v) => serde_json::to_string(&v)?,
        };

        self.status.pings.inc_complete();
        Ok(output)
    }
}

pub async fn clean_cache(config: &Config, limit: u64) -> std::io::Result<()> {
    let cache = download_cache::fs::OfflineFsCache::new(config.cache.directory.clone());
    cache.evict(limit).await
}
