//! Input data format.
//!
//! This combines two very similar formats: one from the StackTraces crash annotation, and one from
//! the minidump-stackwalk output. These are similar enough that the formats are parsed under one
//! merged representation, at the cost of the parser being more permissive than it needs to be for
//! each.
//!
//! Aside from accepting both formats directly, this also supports reading from a crash annotations
//! JSON file (with a `StackTraces` entry which contains a string of JSON in the appropriate
//! format).

use anyhow::Context;
use serde::Deserialize;
use std::borrow::Cow;
use std::collections::HashMap;

// Android stack traces are camelCase rather than snake_case (bug 1931891 should fix this), so
// we use aliases where necessary.

#[derive(Debug)]
pub enum Input<'a> {
    StackTraces(StackTraces<'a>),
    Annotations(Annotations<'a>),
}

impl Default for Input<'_> {
    fn default() -> Self {
        Self::StackTraces(Default::default())
    }
}

#[derive(Debug, Deserialize)]
pub struct Annotations<'a> {
    #[serde(rename = "StackTraces", default)]
    stack_traces: Option<Cow<'a, str>>,
    #[serde(rename = "CPUArchitecture", default)]
    cpu_architecture: Option<Cow<'a, str>>,
}

impl<'a> Input<'a> {
    /// Read the Input from a string.
    pub fn from_str(s: &'a str) -> anyhow::Result<Self> {
        // Peek at the JSON keys to determine the parse path.
        // This allows us to give a better error message, since the annotations parse path will
        // accept any object.
        let value: serde_json::Map<String, serde_json::Value> = serde_json::from_str(s)?;

        Ok(
            if value.contains_key("modules") || value.contains_key("threads") {
                Self::StackTraces(serde_json::from_str(s).context("parsing as stack traces")?)
            } else {
                Self::Annotations(serde_json::from_str(s).context("parsing as annotations")?)
            },
        )
    }

    /// Deserialize a StackTraces object.
    ///
    /// This does some post-processing to normalize the data between different formats, so this should
    /// be used rather than directly deserializing the type.
    pub fn stack_traces<'b>(&'b mut self) -> serde_json::Result<StackTraces<'b>> {
        let mut stacktraces = match self {
            Input::StackTraces(s) => std::mem::take(s),
            Input::Annotations(a) => {
                let mut stacktraces: StackTraces<'b> =
                    if let Some(stack_traces) = &mut a.stack_traces {
                        serde_json::from_str(stack_traces)?
                    } else {
                        Default::default()
                    };
                if let Some(arch) = a.cpu_architecture.take() {
                    stacktraces.system_info = Some(SystemInfo {
                        cpu_arch: Some(arch),
                    });
                }
                stacktraces
            }
        };

        if let Some(crash_info) = stacktraces.minidump_stackwalk_crash_info.take() {
            stacktraces.crash_info = crash_info.into();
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
}

#[derive(Debug, Default, Deserialize)]
pub struct StackTraces<'a> {
    /// Present only in annotation input, otherwise set as part of normalization from
    /// minidump_stackwalk_crash_info.
    #[serde(flatten)]
    pub crash_info: CrashInfo<'a>,
    /// Present only in minidump stackwalk input, otherwise set as part of normalization from
    /// annotation input.
    #[serde(default)]
    pub system_info: Option<SystemInfo<'a>>,
    /// Present only in minidump stackwalk input.
    #[serde(rename = "crash_info", default)]
    minidump_stackwalk_crash_info: Option<StackwalkCrashInfo<'a>>,
    #[serde(borrow, default)]
    pub modules: Vec<Module<'a>>,
    #[serde(default)]
    pub threads: Vec<Thread<'a>>,
}

#[derive(Debug, Default, Deserialize)]
pub struct CrashInfo<'a> {
    #[serde(alias = "crashAddress", default)]
    pub crash_address: Option<Cow<'a, str>>,
    #[serde(alias = "crashThread", default)]
    pub crash_thread: Option<usize>,
    #[serde(alias = "crashType", default)]
    pub crash_type: Option<Cow<'a, str>>,
}

#[derive(Debug, Default, Deserialize)]
struct StackwalkCrashInfo<'a> {
    #[serde(default)]
    pub address: Option<Cow<'a, str>>,
    #[serde(default)]
    pub crashing_thread: Option<usize>,
    #[serde(rename = "type", default)]
    pub crash_type: Option<Cow<'a, str>>,
}

#[derive(Debug, Default, Deserialize)]
pub struct SystemInfo<'a> {
    #[serde(default)]
    pub cpu_arch: Option<Cow<'a, str>>,
}

impl<'a> From<StackwalkCrashInfo<'a>> for CrashInfo<'a> {
    fn from(value: StackwalkCrashInfo<'a>) -> Self {
        CrashInfo {
            crash_address: value.address,
            crash_thread: value.crashing_thread,
            crash_type: value.crash_type,
        }
    }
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

pub type OtherEntries = HashMap<String, serde_json::Value>;

#[derive(Debug, Deserialize)]
pub struct Thread<'a> {
    #[serde(borrow, default)]
    pub frames: Vec<Frame<'a>>,
    #[serde(flatten)]
    pub other_entries: OtherEntries,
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
    #[serde(flatten)]
    pub other_entries: OtherEntries,
}
