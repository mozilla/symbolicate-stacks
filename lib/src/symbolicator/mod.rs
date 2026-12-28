use super::Config;
use crate::config::{FrameLimit, SymbolServers, Symbolicate};
use crate::input;
use anyhow::Context;
use debugid::DebugId;
use download_cache::fs::FsCache;
use futures_util::{future::FutureExt, stream::StreamExt};
use samply_symbols::{
    FileAndPathHelper, FileAndPathHelperResult, FileLocation, FramesLookupResult, LibraryInfo,
    LookupAddress, SymbolManager, SyncAddressInfo,
};
use std::{collections::HashMap, sync::Arc};
use tokio::sync::Semaphore;

mod breakpad;
mod symbol_maps;
mod symsrv;

pub struct Symbolicator {
    symbol_manager: Arc<SymbolManager<FileHelper>>,
    symbol_maps: symbol_maps::SymbolMaps,
    config: Symbolicate,
}

impl Symbolicator {
    pub fn new(config: &Config, _status: &Arc<crate::Status>) -> anyhow::Result<Self> {
        let helper = FileHelper::new(config)?;
        Ok(Symbolicator {
            symbol_manager: Arc::new(SymbolManager::with_helper(helper)),
            symbol_maps: Default::default(),
            config: config.symbolicate.clone(),
        })
    }

    pub fn symbolicate(
        &self,
        stack_traces_json: String,
    ) -> impl std::future::Future<Output = anyhow::Result<Symbolicated>> {
        let symbol_map_getter = self.symbol_maps.getter(self.symbol_manager.clone());

        // Spawn a task to ensure that all calls to symbolicate are executed concurrently, which
        // avoids potential deadlock if the cache limit is reached (sequencing would introduce
        // unnecessary execution dependencies).
        let only_crashing_thread = self.config.only_crashing_thread;
        let frame_limiter = FrameLimiter::new(self.config.frame_limit);
        tokio::spawn(async move {
            let mut input = match input::Input::from_str(&stack_traces_json) {
                Ok(i) => i,
                Err(e) => {
                    log::error!("failed to parse stack traces: {e:#}");
                    Default::default()
                }
            };
            let mut stack_traces =
                match input.stack_traces() {
                    Ok(st) => st,
                    Err(e) => {
                        log::error!("failed to parse stack traces: {e:#}");
                        Default::default()
                    }
                };

            // Use the architecture to determine the pointer size for formatting output.
            let is_32bit = stack_traces.system_info.and_then(|si| si.cpu_arch).map(|arch|
                match arch.as_ref() {
                    "x86" | "arm" | "ppc" => true,
                    _ => false,
                }
            ).unwrap_or_default();

            fn thread_data(t: input::Thread<'_>) -> (Vec<Frame>, input::OtherEntries) {
                (t.frames.into_iter().map(Frame::from).collect(), t.other_entries)
            }

            let mut threads = {
                let mut threads: Vec<Memo<input::Thread<'_>, (Vec<Frame>, input::OtherEntries)>> = stack_traces
                    .threads
                    .into_iter()
                    .map(Memo::new)
                    .collect::<Vec<_>>();

                if let Some(mut ind) = stack_traces.crash_info.crash_thread {
                    // Add an empty thread and adjust the crash thread if out-of-bounds
                    if ind >= threads.len() {
                        log::debug!("crashing thread index out of bounds: creating a new thread with no frames as the crashing thread");
                        ind = threads.len();
                        stack_traces.crash_info.crash_thread = Some(ind);
                        threads.push(Memo::output(Default::default()));
                    }

                    // Use the crash address directly if no frame data is available
                    let (frames, _) = threads[ind].get(thread_data);
                    if frames.is_empty() {
                        if let Some(ip) = stack_traces
                            .crash_info
                            .crash_address
                            .as_ref()
                            .and_then(|s| parse_hex(s).ok())
                        {
                            log::debug!("no frames in crashing thread: using crash address");
                            frames.push(Frame {
                                ip,
                                module_index: None,
                                info: FrameInfo::Symbol(Default::default()),
                            });
                        }
                    }
                }

                if only_crashing_thread {
                    if let Some(ind) = stack_traces.crash_info.crash_thread {
                        threads
                            .into_iter()
                            .nth(ind)
                            .map(|m| m.into_output(thread_data))
                            .into_iter()
                            .collect::<Vec<_>>()
                    } else {
                        Default::default()
                    }
                } else {
                    threads
                        .into_iter()
                        .map(|m| m.into_output(thread_data))
                        .collect()
                }
            };

            // Limit thread frames to process
            if let Some(limiter) = &frame_limiter {
                threads.iter_mut().for_each(|frames| limiter.limit(&mut frames.0));
            }

            // Populate offset, module, and module_offset
            for (ip, module_index, info) in threads.iter_mut().map(|f| &mut f.0).flatten()
                .filter_map(|f| f.as_symbol_mut())
            {
                info.offset = Some(Pointer::new(ip, is_32bit));

                if let Some(m) = module_index.and_then(|i| stack_traces.modules.get(i)) {
                    info.module = m
                        .filename
                        .as_ref()
                        .or(m.debug_file.as_ref())
                        .map(|s| s.to_string());
                    if let Some(base) = m.base_address.as_ref().and_then(|b| parse_hex(b).ok()) {
                        match ip.checked_sub(base).ok_or("base address beyond instruction pointer")
                            .and_then(|offset| offset.try_into().map_err(|_| "could not convert to a u32"))
                        {
                            Ok(v) => info.module_offset = Some(Pointer::new(v, is_32bit)),
                            Err(e) => log::error!(
                                "error getting module offset (ip={ip}, base_address={base}): {e}"
                            )
                        }
                    }
                }
            }

            let used_modules: std::collections::HashSet<usize> = threads
                .iter()
                .map(|t| &t.0)
                .flatten()
                .filter_map(|f| f.module_index)
                .collect();

            let modules: Vec<(usize, Key)> = used_modules
                .into_iter()
                .filter_map(|i| match Key::try_from(stack_traces.modules.get(i)?) {
                    Err(e) => {
                        log::debug!("failed to get module: {e:#}");
                        None
                    }
                    Ok(key) => Some((i, key)),
                })
                .collect();

            // This creates a FuturesUnordered for resolving modules. As they are available, we'll
            // fill out all the relevant frames. It's important to poll them all concurrently to
            // avoid dependency deadlock (accidentally imposing some ordering of module
            // availability).
            let mut modules = symbol_map_getter.get_symbol_maps(modules);

            'modules: while let Some((index, map)) = modules.next().await {
                let map = match map {
                    Ok(Some(map)) => map,
                    Ok(None) => continue 'modules,
                    Err(e) => {
                        let mut eref: Option<&(dyn std::error::Error + 'static)> = Some(e.as_ref());
                        while let Some(e) = eref {
                            if let Some(e) = e.downcast_ref::<NotFoundError>() {
                                log::debug!("{e}");
                                continue 'modules;
                            }
                            eref = e.source();
                        }
                        log::warn!("{e}");
                        continue 'modules;
                    }
                };
                for info in threads
                    .iter_mut()
                    .map(|f| &mut f.0)
                    .flatten()
                    .filter(|f| f.ip != 0 && f.module_index == Some(index))
                    .filter_map(|f| f.info.as_symbol_mut())
                {
                    let Some(offset) = info.module_offset else { continue };

                    if let Some(SyncAddressInfo { frames, symbol }) =
                        map.lookup_sync(LookupAddress::Relative(offset.value))
                    {
                        info.function_offset = offset.value.checked_sub(symbol.address).map(|v| Pointer::new(v, is_32bit));

                        let create_symbol_info = |f: samply_symbols::FrameDebugInfo| {
                            SymbolInfo {
                                function: f.function,
                                file: f.file_path.map(|p| match p.mapped_path() {
                                    Some(mapped) => mapped.to_special_path_str(),
                                    None => p.raw_path().to_string(),
                                }),
                                line: f.line_number,
                            }
                        };

                        if let Some(FramesLookupResult::Available(mut frames)) = frames {
                            if let Some(outer) = frames.pop() {
                                info.symbol_info = create_symbol_info(outer);
                                info.inlines = frames.into_iter().map(create_symbol_info).collect();
                                info.missing_symbols = false;
                            }
                        }
                    }
                }
            }

            // Combine symbolicated thread frames.
            let threads = threads
                .into_iter()
                .map(|(frames, forwarded_entries)| {
                    let mut frames: Vec<FrameInfo> = frames
                        .into_iter()
                        .map(|f| f.info)
                        .collect();

                    for (i, f) in frames.iter_mut().enumerate() {
                        if let Some(info) = f.as_symbol_mut() {
                            info.frame = i;
                        }
                    }

                    ThreadInfo { frame_count: frames.len(), frames, forwarded_entries }
                })
                .collect();

            Ok(Symbolicated {
                reason: stack_traces.crash_info.crash_type.map(|s| s.into_owned()),
                crashing_thread: only_crashing_thread.then_some(0).or(stack_traces.crash_info.crash_thread),
                threads,
            })
        })
        .map(|r| r.map_err(anyhow::Error::from).and_then(|r| r))
    }
}

enum Memo<T, U> {
    Input(Option<T>),
    Output(U),
}

impl<T, U> Memo<T, U> {
    pub fn new(input: T) -> Self {
        Memo::Input(Some(input))
    }

    pub fn output(output: U) -> Self {
        Memo::Output(output)
    }

    pub fn get<F: FnOnce(T) -> U>(&mut self, f: F) -> &mut U {
        if let Self::Input(i) = self {
            *self = Self::Output(f(i.take().unwrap()));
        }
        if let Self::Output(o) = self {
            o
        } else {
            unreachable!()
        }
    }

    pub fn into_output<F: FnOnce(T) -> U>(self, f: F) -> U {
        match self {
            Self::Input(i) => f(i.unwrap()),
            Self::Output(o) => o,
        }
    }
}

#[derive(Debug)]
struct Frame {
    ip: u64,
    module_index: Option<usize>,
    info: FrameInfo,
}

impl Frame {
    pub fn as_symbol_mut(&mut self) -> Option<(u64, Option<usize>, &mut FrameSymbolInfo)> {
        self.info
            .as_symbol_mut()
            .map(|s| (self.ip, self.module_index, s))
    }
}

#[derive(Debug, serde::Serialize)]
pub struct Symbolicated {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crashing_thread: Option<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub threads: Vec<ThreadInfo>,
}

#[derive(Debug, serde::Serialize)]
pub struct ThreadInfo {
    // Put forwarded entries first so that values we set will overwrite them
    #[serde(flatten)]
    forwarded_entries: input::OtherEntries,
    pub frame_count: usize,
    pub frames: Vec<FrameInfo>,
}

#[derive(Debug, serde::Serialize, Default)]
pub struct SymbolInfo {
    #[serde(skip_serializing_if = "Option::is_none")]
    function: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<u32>,
}

#[derive(Debug, serde::Serialize)]
#[serde(untagged)]
pub enum FrameInfo {
    Omitted { omitted: usize },
    Error { error: String },
    Symbol(FrameSymbolInfo),
}

impl FrameInfo {
    fn as_symbol_mut(&mut self) -> Option<&mut FrameSymbolInfo> {
        match self {
            Self::Symbol(s) => Some(s),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Pointer<T> {
    pub value: T,
    pub format_32bit: bool,
}

impl<T> Pointer<T> {
    fn new(value: T, format_32bit: bool) -> Self {
        Self {
            value,
            format_32bit,
        }
    }
}

impl<T: std::fmt::Display + std::fmt::LowerHex> serde::Serialize for Pointer<T> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        if self.format_32bit {
            serializer.serialize_str(&format!("{:#010x}", self.value))
        } else {
            serializer.serialize_str(&format!("{:#018x}", self.value))
        }
    }
}

#[derive(Debug, serde::Serialize)]
pub struct FrameSymbolInfo {
    // Put forwarded entries first so that values we set will overwrite them
    #[serde(flatten)]
    forwarded_entries: input::OtherEntries,
    frame: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    offset: Option<Pointer<u64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    module: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    module_offset: Option<Pointer<u32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    function_offset: Option<Pointer<u32>>,
    missing_symbols: bool,
    #[serde(flatten)]
    symbol_info: SymbolInfo,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    inlines: Vec<SymbolInfo>,
}

impl Default for FrameSymbolInfo {
    fn default() -> Self {
        Self {
            frame: 0,
            offset: None,
            module: None,
            module_offset: None,
            function_offset: None,
            missing_symbols: true,
            symbol_info: Default::default(),
            inlines: Default::default(),
            forwarded_entries: Default::default(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct FrameLimiter {
    max_frames: usize,
    keep_top: usize,
}

impl FrameLimiter {
    pub fn new(frame_limit: FrameLimit) -> Option<Self> {
        match frame_limit {
            FrameLimit::None => None,
            FrameLimit::Top(n) => Some(Self {
                max_frames: n,
                keep_top: n,
            }),
            FrameLimit::TopAndBottom { top, bottom } => Some(Self {
                max_frames: top + bottom,
                keep_top: top,
            }),
        }
    }

    pub fn limit(&self, frames: &mut Vec<Frame>) {
        if frames.len() <= self.max_frames {
            return;
        }

        let to_omit = frames.len() - self.max_frames;
        frames.splice(
            self.keep_top..(self.keep_top + to_omit),
            [Frame {
                ip: 0,
                module_index: None,
                info: FrameInfo::Omitted { omitted: to_omit },
            }],
        );
    }
}

fn parse_hex(s: &str) -> anyhow::Result<u64> {
    u64::from_str_radix(s.trim_start_matches("0x"), 16)
        .with_context(|| format!("parsing {s} as hex"))
}

impl From<input::Frame<'_>> for Frame {
    fn from(value: input::Frame) -> Self {
        match parse_hex(&value.ip) {
            Ok(ip) => Frame {
                ip,
                module_index: value.module_index,
                info: FrameInfo::Symbol(FrameSymbolInfo {
                    forwarded_entries: value.other_entries,
                    ..Default::default()
                }),
            },
            Err(e) => {
                log::error!("{e:#}");
                Frame {
                    ip: 0,
                    module_index: value.module_index,
                    info: FrameInfo::Error {
                        error: format!("{e:#}"),
                    },
                }
            }
        }
    }
}

impl TryFrom<&input::Module<'_>> for Key {
    type Error = anyhow::Error;

    fn try_from(value: &input::Module<'_>) -> Result<Self, Self::Error> {
        Ok(Self {
            // Fix the debug file entries of modules to only be the file basenames. This is fixed
            // by bug 1931237 but it will take a while to get into release.
            // `unwrap` will never fail because `rsplit` is guaranteed to return at least one
            // value.
            debug_name: value
                .debug_file
                .as_ref()
                .and_then(|s| (!s.is_empty()).then_some(s))
                .context("missing debug_file")?
                .rsplit("/")
                .next()
                .unwrap()
                .into(),
            debug_id: value
                .debug_id
                .as_ref()
                .and_then(|s| (!s.is_empty()).then_some(s))
                .context("missing debug_id")?
                .parse()
                .with_context(|| format!("'{}'", value.debug_id.as_ref().unwrap()))?,
        })
    }
}

#[derive(Clone)]
struct Location {
    key: Key,
    symindex: bool,
}

impl std::fmt::Debug for Location {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct(std::any::type_name::<Self>())
            .field("key", &self.key)
            .field("symindex", &self.symindex)
            .finish_non_exhaustive()
    }
}

impl std::fmt::Display for Location {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.key.fmt(f)?;
        if self.symindex {
            write!(f, ".symindex")?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Key {
    pub debug_name: String,
    pub debug_id: DebugId,
}

impl std::fmt::Display for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.debug_name, self.debug_id.breakpad())
    }
}

impl download_cache::fs::CacheKey for Key {
    fn cache_key(&self) -> std::path::PathBuf {
        let mut path = std::path::PathBuf::new();
        path.push(&self.debug_name);
        path.push(self.debug_id.breakpad().to_string());
        path
    }
}

impl FileLocation for Location {
    fn location_for_dyld_subcache(&self, _suffix: &str) -> Option<Self> {
        None
    }

    fn location_for_external_object_file(&self, _object_file: &str) -> Option<Self> {
        None
    }

    fn location_for_pdb_from_binary(&self, _pdb_path_in_binary: &str) -> Option<Self> {
        None
    }

    fn location_for_source_file(&self, _source_file_path: &str) -> Option<Self> {
        None
    }

    fn location_for_breakpad_symindex(&self) -> Option<Self> {
        let mut loc = self.clone();
        loc.symindex = true;
        Some(loc)
    }

    fn location_for_dwo(&self, _comp_dir: &str, _path: &str) -> Option<Self> {
        None
    }

    fn location_for_dwp(&self) -> Option<Self> {
        None
    }
}

struct FileHelper {
    cache: FsCache,
    symbol_servers: SymbolServers,
    downloads: Semaphore,
    loaded_files: std::sync::Mutex<HashMap<Key, Loaded>>,
}

struct Loaded {
    mapped: Arc<memmap2::Mmap>,
    breakpad_symindex_mapped: BreakpadSymindex,
}

enum BreakpadSymindex {
    None,
    Path(std::path::PathBuf),
    Loaded(Arc<memmap2::Mmap>),
}

impl FileHelper {
    fn new(config: &Config) -> anyhow::Result<Self> {
        let cache_dir = config.cache.directory.clone();
        let symbol_servers = config.symbol_servers.clone();
        let downloads = Semaphore::new(config.symbol_servers.concurrency);
        let client = reqwest::Client::builder()
            .user_agent(super::APP_USER_AGENT)
            .build()?;
        let cache = FsCache::new(cache_dir, client);

        Ok(FileHelper {
            cache,
            symbol_servers,
            downloads,
            loaded_files: Default::default(),
        })
    }

    fn get_breakpad_symindex_mapped(&self, key: &Key) -> Option<Arc<memmap2::Mmap>> {
        let mut guard = self.loaded_files.lock().unwrap();
        let loaded = guard.get_mut(key)?;
        match std::mem::replace(&mut loaded.breakpad_symindex_mapped, BreakpadSymindex::None) {
            BreakpadSymindex::None => None,
            BreakpadSymindex::Path(p) => {
                let f = std::fs::File::open(p).ok()?;
                let mmap = Arc::new(unsafe { memmap2::Mmap::map(&f) }.ok()?);
                loaded.breakpad_symindex_mapped = BreakpadSymindex::Loaded(mmap.clone());
                Some(mmap)
            }
            BreakpadSymindex::Loaded(l) => Some(l.clone()),
        }
    }

    fn symbol_server_urls(&self, key: &Key) -> Vec<download_cache::fs::Url> {
        let mut urls = Vec::new();
        breakpad::get_urls(&self.symbol_servers.breakpad, key, &mut urls);

        if let Err(e) = symsrv::get_urls(&self.symbol_servers.windows, key, &mut urls) {
            log::debug!("failed to get symsrv urls for {key}: {e:#}");
        }

        urls
    }

    async fn do_load_file(&self, location: Location) -> FileAndPathHelperResult<Contents> {
        if !self
            .loaded_files
            .lock()
            .unwrap()
            .contains_key(&location.key)
        {
            let loaded = loop {
                let files = 'files: {
                    // Try an offline get before acquiring a download permit.
                    if let Some(files) = self.cache.get_offline(&location.key) {
                        break 'files files;
                    }

                    let _permit = self.downloads.acquire().await;

                    if let Some(files) = self
                        .cache
                        .get(&location.key, self.symbol_server_urls(&location.key))
                        .await?
                    {
                        break 'files files;
                    } else {
                        return Err(NotFoundError(location).into());
                    }
                };

                match std::fs::File::open(files.primary()) {
                    Ok(file) => {
                        let mapped = Arc::new(
                            unsafe { memmap2::Mmap::map(&file) }.context("failed to map file")?,
                        );
                        break Loaded {
                            mapped,
                            breakpad_symindex_mapped: BreakpadSymindex::Path(
                                breakpad::symindex_path(&files),
                            ),
                        };
                    }
                    Err(e) => {
                        if e.kind() != std::io::ErrorKind::NotFound {
                            return Err(e.into());
                        }
                        // Otherwise, download again in case the file was deleted before we
                        // could open it.
                    }
                }
            };

            let prev = self
                .loaded_files
                .lock()
                .unwrap()
                .insert(location.key.clone(), loaded);
            assert!(
                prev.is_none(),
                "load_file should only be called with a particular location once"
            );
        }

        if !location.symindex {
            Ok(Contents(
                self.loaded_files
                    .lock()
                    .unwrap()
                    .get(&location.key)
                    .unwrap()
                    .mapped
                    .clone(),
            ))
        } else {
            match self.get_breakpad_symindex_mapped(&location.key) {
                Some(mapped) => Ok(Contents(mapped)),
                None => Err(format!("failed to map symindex file for {location}").into()),
            }
        }
    }
}

struct Contents(Arc<memmap2::Mmap>);

impl std::ops::Deref for Contents {
    type Target = [u8];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// An error which occurs when a debug file isn't found.
#[derive(Debug)]
struct NotFoundError(Location);

impl std::fmt::Display for NotFoundError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "could not find debug file in symbol servers for {}",
            self.0
        )
    }
}

impl std::error::Error for NotFoundError {}

impl FileAndPathHelper for FileHelper {
    type F = Contents;
    type FL = Location;

    fn get_candidate_paths_for_debug_file(
        &self,
        _info: &LibraryInfo,
    ) -> FileAndPathHelperResult<Vec<samply_symbols::CandidatePathInfo<Self::FL>>> {
        Ok(vec![])
    }

    fn get_candidate_paths_for_binary(
        &self,
        _info: &LibraryInfo,
    ) -> FileAndPathHelperResult<Vec<samply_symbols::CandidatePathInfo<Self::FL>>> {
        Ok(vec![])
    }

    fn get_dyld_shared_cache_paths(
        &self,
        _arch: Option<&str>,
    ) -> FileAndPathHelperResult<Vec<Self::FL>> {
        Ok(vec![])
    }

    fn load_file(
        &self,
        location: Self::FL,
    ) -> std::pin::Pin<
        Box<
            dyn samply_symbols::OptionallySendFuture<Output = FileAndPathHelperResult<Self::F>>
                + '_,
        >,
    > {
        Box::pin(async move { self.do_load_file(location).await })
    }
}
