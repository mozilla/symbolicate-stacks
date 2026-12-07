//! Input data format.
//!
//! This combines two very similar formats: one from the StackTraces crash annotation, and one from
//! the minidump-stackwalk output. These are similar enough that the formats are parsed under one
//! merged representation, at the cost of the parser being more permissive than it needs to be for
//! each.

use serde::Deserialize;
use std::borrow::Cow;
use std::collections::HashMap;

// Android stack traces are camelCase rather than snake_case (bug 1931891 should fix this), so
// we use aliases where necessary.

/// Deserialize a StackTraces object.
///
/// This does some post-processing to normalize the data between different formats, so this should
/// be used rather than directly deserializing the type.
pub fn deserialize_stacktraces<'a>(input: &'a str) -> serde_json::Result<StackTraces<'a>> {
    let mut stacktraces: StackTraces<'a> = serde_json::from_str(input)?;
    if let Some(crash_info) = stacktraces.minidump_stackwalk_crash_info.take() {
        stacktraces.crash_info = crash_info;
    }

    let module_indices: HashMap<&str, usize> = stacktraces
        .modules
        .iter()
        .enumerate()
        .filter_map(|(i, m)| m.filename.as_deref().map(|f| (f, i)))
        .collect();

    for frame in stacktraces
        .threads
        .iter_mut()
        .flat_map(|t| t.frames.iter_mut())
    {
        if let (Some(module), None) = (frame.module.as_ref(), frame.module_index) {
            frame.module_index = module_indices.get(module.as_ref()).copied();
        }
    }

    // Temporary workaround for https://bugzilla.mozilla.org/show_bug.cgi?id=1954819
    // Firefox only configures minidump-analyzer to include all threads for crashes
    // identified as hangs. They are far less common than normal crashes, for which only
    // the crashing thread is included (and the crash_thread index is 0). Default to 0 here
    // to be able to process the old data with potentially missing `crash_thread` values.
    stacktraces.crash_info.crash_thread.get_or_insert_default();

    Ok(stacktraces)
}

#[derive(Debug, Default, Deserialize)]
pub struct StackTraces<'a> {
    #[serde(flatten)]
    pub crash_info: CrashInfo<'a>,
    #[serde(rename = "crash_info", default)]
    minidump_stackwalk_crash_info: Option<CrashInfo<'a>>,
    #[serde(borrow, default)]
    pub modules: Vec<Module<'a>>,
    #[serde(default)]
    pub threads: Vec<Thread<'a>>,
}

/// The combination of aliases here and duplication with flattening in `StackTraces` covers both the
/// crash annotation and minidump-stackwalk cases.
///
/// For minidump-stackwalk, at the top level we expect
/// ```json
/// {
///   ...
///   "crash_info": {
///     ...
///     "address": ...,
///     "crashing_thread": ...,
///     "type": ...,
///   }
/// }
/// ```
///
/// whereas for the StackTraces crash annotation, at the top level we expect
/// ```json
/// {
///   ...
///   "crash_address" (or "crashAddress"): ...,
///   "crash_thread" (or "crashThread"): ...,
///   "crash_type" (or "crashType"): ...,
/// }
/// ```
#[derive(Debug, Default, Deserialize)]
pub struct CrashInfo<'a> {
    #[serde(alias = "crashAddress", alias = "address", default)]
    pub crash_address: Option<Cow<'a, str>>,
    #[serde(alias = "crashThread", alias = "crashing_thread", default)]
    pub crash_thread: Option<usize>,
    #[serde(alias = "crashType", alias = "type", default)]
    pub crash_type: Option<Cow<'a, str>>,
}

#[derive(Debug, Deserialize)]
pub struct Module<'a> {
    #[serde(alias = "baseAddress", alias = "base_addr", default)]
    pub base_address: Option<Cow<'a, str>>,
    #[serde(alias = "endAddress", alias = "end_addr", default)]
    #[allow(unused)]
    pub end_address: Option<Cow<'a, str>>,
    #[serde(default)]
    pub filename: Option<Cow<'a, str>>,
    #[serde(alias = "codeId", default)]
    #[allow(unused)]
    pub code_id: Option<Cow<'a, str>>,
    #[serde(alias = "debugFile", default)]
    pub debug_file: Option<Cow<'a, str>>,
    #[serde(alias = "debugId", default)]
    pub debug_id: Option<Cow<'a, str>>,
    #[serde(default)]
    #[allow(unused)]
    pub version: Option<Cow<'a, str>>,
}

#[derive(Debug, Deserialize)]
pub struct Thread<'a> {
    #[serde(borrow, default)]
    pub frames: Vec<Frame<'a>>,
}

#[derive(Debug, Deserialize)]
pub struct Frame<'a> {
    #[serde(alias = "offset")]
    pub ip: Cow<'a, str>,
    /// Present only in StackTraces annotation.
    #[serde(alias = "moduleIndex", default)]
    pub module_index: Option<usize>,
    /// Present only in minidump-stackwalk output.
    #[serde(default)]
    module: Option<Cow<'a, str>>,
    #[allow(unused)]
    pub trust: Cow<'a, str>,
}
