//! The JSON wire protocol of `remote/PROTOCOL.md`, version 1
//!
//! Every bounded or patterned field is a newtype that can only hold a value the protocol
//! allows, and deserializing parses into those types, so a `CheckRequest` or a
//! `CheckResponse` that exists is a valid one

use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// The protocol version this crate speaks
pub const PROTOCOL_VERSION: u32 = 1;
/// The largest request body the gateway and backend accept, in bytes
pub const MAX_BODY_BYTES: usize = 512 * 1024;
/// The most files one request may carry
pub const MAX_FILES: usize = 64;
/// The longest module name, in bytes
pub const MAX_NAME_LEN: usize = 64;
/// The longest job id, in bytes
pub const MAX_JOB_ID_LEN: usize = 128;
/// Most notes a response carries
pub const MAX_NOTES: usize = 64;
/// Longest note in characters
pub const MAX_NOTE_CHARS: usize = 1000;

/// A protocol rule that a value breaks
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProtocolError {
    #[error("module name {0:?} must be 1 to 64 of [A-Za-z0-9_] with at least one letter")]
    ModuleName(String),
    #[error("file name {0:?} must be a module name followed by .tla or .cfg")]
    FileName(String),
    #[error("{field} is {value}, outside {min}..={max}")]
    OutOfRange {
        field: &'static str,
        value: u64,
        min: u64,
        max: u64,
    },
    #[error("the request has {0} files; at most 64 are allowed")]
    TooManyFiles(usize),
    #[error("the request has no {0}")]
    MissingFile(String),
    #[error("cfg_name {0} does not end in .cfg")]
    CfgNotCfg(String),
    #[error("the request body is {0} bytes; at most 524288 are allowed")]
    TooLarge(usize),
    #[error("job id {0:?} must be 1 to 128 of [A-Za-z0-9_-]")]
    JobId(String),
    #[error("status {status} needs field {field}")]
    MissingField {
        status: &'static str,
        field: &'static str,
    },
    #[error("status {status} must not carry field {field}")]
    UnexpectedField {
        status: &'static str,
        field: &'static str,
    },
    #[error("the response has {0} notes; at most 64 are allowed")]
    TooManyNotes(usize),
    #[error("a note is {0} characters; at most 1000 are allowed")]
    NoteTooLong(usize),
}

/// A TLA+ module name the protocol allows: 1 to 64 of `[A-Za-z0-9_]` with at least one letter
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ModuleName(String);

impl ModuleName {
    /// Parses `s` as a module name
    pub fn parse(s: &str) -> Result<Self, ProtocolError> {
        let ok = !s.is_empty()
            && s.len() <= MAX_NAME_LEN
            && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            && s.bytes().any(|b| b.is_ascii_alphabetic());
        if ok {
            Ok(Self(s.to_owned()))
        } else {
            Err(ProtocolError::ModuleName(s.to_owned()))
        }
    }

    /// The name as written
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ModuleName {
    type Error = ProtocolError;

    fn try_from(s: String) -> Result<Self, Self::Error> {
        Self::parse(&s)
    }
}

impl From<ModuleName> for String {
    fn from(m: ModuleName) -> Self {
        m.0
    }
}

impl fmt::Display for ModuleName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// What a bundled file holds
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FileKind {
    /// A `.tla` module
    Tla,
    /// A `.cfg` TLC config
    Cfg,
}

impl FileKind {
    fn ext(self) -> &'static str {
        match self {
            Self::Tla => "tla",
            Self::Cfg => "cfg",
        }
    }
}

/// A flat file name the protocol allows: a module name followed by `.tla` or `.cfg`, so it can
/// never hold a path separator, `..` or a leading dot
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct FileName {
    stem: ModuleName,
    kind: FileKind,
}

impl FileName {
    /// `<module>.tla`
    pub fn tla(stem: ModuleName) -> Self {
        Self {
            stem,
            kind: FileKind::Tla,
        }
    }

    /// `<stem>.cfg`
    pub fn cfg(stem: ModuleName) -> Self {
        Self {
            stem,
            kind: FileKind::Cfg,
        }
    }

    /// Parses `s` as a flat `.tla` or `.cfg` file name
    pub fn parse(s: &str) -> Result<Self, ProtocolError> {
        let bad = || ProtocolError::FileName(s.to_owned());
        let (stem, ext) = s.rsplit_once('.').ok_or_else(bad)?;
        let kind = match ext {
            "tla" => FileKind::Tla,
            "cfg" => FileKind::Cfg,
            _ => return Err(bad()),
        };
        let stem = ModuleName::parse(stem).map_err(|_| bad())?;
        Ok(Self { stem, kind })
    }

    /// The name without its extension
    pub fn stem(&self) -> &ModuleName {
        &self.stem
    }

    /// Whether it names a module or a config
    pub fn kind(&self) -> FileKind {
        self.kind
    }
}

impl TryFrom<String> for FileName {
    type Error = ProtocolError;

    fn try_from(s: String) -> Result<Self, Self::Error> {
        Self::parse(&s)
    }
}

impl From<FileName> for String {
    fn from(f: FileName) -> Self {
        f.to_string()
    }
}

impl fmt::Display for FileName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.stem, self.kind.ext())
    }
}

macro_rules! bounded {
    ($(#[$doc:meta])* $name:ident: $t:ty, $field:literal, $min:expr, $max:expr) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "u64", into = "u64")]
        pub struct $name($t);

        impl $name {
            /// The smallest value allowed
            pub const MIN: $t = $min;
            /// The largest value allowed
            pub const MAX: $t = $max;

            /// The value, which is within `MIN..=MAX`
            pub fn get(self) -> $t {
                self.0
            }
        }

        impl TryFrom<u64> for $name {
            type Error = ProtocolError;

            fn try_from(v: u64) -> Result<Self, Self::Error> {
                match <$t>::try_from(v) {
                    Ok(x) if (Self::MIN..=Self::MAX).contains(&x) => Ok(Self(x)),
                    _ => Err(ProtocolError::OutOfRange { field: $field, value: v, min: u64::from(Self::MIN), max: u64::from(Self::MAX) }),
                }
            }
        }

        impl From<$name> for u64 {
            fn from(v: $name) -> u64 {
                u64::from(v.0)
            }
        }
    };
}

bounded!(
    /// Buckets of the compact visited set (`--compact`), 64 bytes each
    CompactBuckets: u64, "compact_buckets", 1 << 10, 1 << 28
);
bounded!(
    /// Fingerprint-table slots (`--slots`), 8 bytes each
    Slots: u64, "slots", 1 << 10, 1 << 31
);
bounded!(
    /// Bits for an integer the spec leaves unbounded (`--int-bits`)
    IntBits: u8, "int_bits", 2, 16
);

/// The GPU a check runs on
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GpuTier {
    /// NVIDIA L40S, 48 GB
    #[default]
    L40s,
    /// NVIDIA H100, 80 GB
    H100,
}

/// Generator and search options of a check
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct CheckOptions {
    /// Check safety only when the cfg lists liveness properties, instead of refusing
    pub skip_liveness: bool,
    /// Keep the visited set in a compact table of this many buckets
    pub compact_buckets: Option<CompactBuckets>,
    /// Fingerprint-table slots; the server's default when `None`
    pub slots: Option<Slots>,
    /// Bits for unbounded integers; the generator's default when `None`
    pub int_bits: Option<IntBits>,
    /// The GPU to run on
    pub gpu_tier: GpuTier,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireCheckRequest {
    root_module: ModuleName,
    cfg_name: FileName,
    files: BTreeMap<FileName, String>,
    #[serde(default)]
    options: CheckOptions,
}

/// A `POST /v1/check` body: a root module, its config, every local module it needs and the
/// options, checked against every rule of the protocol
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "WireCheckRequest")]
pub struct CheckRequest {
    root_module: ModuleName,
    cfg_name: FileName,
    files: BTreeMap<FileName, String>,
    options: CheckOptions,
}

impl CheckRequest {
    /// Builds a request, refusing one whose root module or cfg is missing from `files`, with too
    /// many files, or whose JSON body would exceed `MAX_BODY_BYTES`
    pub fn new(
        root_module: ModuleName,
        cfg_name: FileName,
        files: BTreeMap<FileName, String>,
        options: CheckOptions,
    ) -> Result<Self, ProtocolError> {
        if files.len() > MAX_FILES {
            return Err(ProtocolError::TooManyFiles(files.len()));
        }
        if cfg_name.kind() != FileKind::Cfg {
            return Err(ProtocolError::CfgNotCfg(cfg_name.to_string()));
        }
        let root_file = FileName::tla(root_module.clone());
        for needed in [&root_file, &cfg_name] {
            if !files.contains_key(needed) {
                return Err(ProtocolError::MissingFile(needed.to_string()));
            }
        }
        let req = Self {
            root_module,
            cfg_name,
            files,
            options,
        };
        let len = req.body_len();
        if len > MAX_BODY_BYTES {
            return Err(ProtocolError::TooLarge(len));
        }
        Ok(req)
    }

    /// The module the check starts from
    pub fn root_module(&self) -> &ModuleName {
        &self.root_module
    }

    /// The config the check uses
    pub fn cfg_name(&self) -> &FileName {
        &self.cfg_name
    }

    /// Every file sent, by name
    pub fn files(&self) -> &BTreeMap<FileName, String> {
        &self.files
    }

    /// The generator and search options
    pub fn options(&self) -> &CheckOptions {
        &self.options
    }

    /// Length of the JSON body in bytes
    pub fn body_len(&self) -> usize {
        // serializing maps of strings and bounded numbers cannot fail
        serde_json::to_vec(self).map_or(usize::MAX, |v| v.len())
    }
}

impl TryFrom<WireCheckRequest> for CheckRequest {
    type Error = ProtocolError;

    fn try_from(w: WireCheckRequest) -> Result<Self, Self::Error> {
        Self::new(w.root_module, w.cfg_name, w.files, w.options)
    }
}

/// A backend job id, safe to put in a URL path: 1 to 128 of `[A-Za-z0-9_-]`
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct JobId(String);

impl JobId {
    /// Parses `s` as a job id
    pub fn parse(s: &str) -> Result<Self, ProtocolError> {
        let ok = !s.is_empty()
            && s.len() <= MAX_JOB_ID_LEN
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        if ok {
            Ok(Self(s.to_owned()))
        } else {
            Err(ProtocolError::JobId(s.to_owned()))
        }
    }

    /// The id as sent
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for JobId {
    type Error = ProtocolError;

    fn try_from(s: String) -> Result<Self, Self::Error> {
        Self::parse(&s)
    }
}

impl From<JobId> for String {
    fn from(j: JobId) -> Self {
        j.0
    }
}

impl fmt::Display for JobId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// TLC's three counts for a search that finished
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts {
    /// Distinct states
    pub distinct: u64,
    /// Generated states
    pub generated: u64,
    /// Search depth
    pub depth: u64,
}

/// What a finished check found
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Every reachable state passed
    Ok(Counts),
    /// A reachable state fails this invariant or `[]P` property
    Invariant { name: String },
    /// A reachable state has no successor
    Deadlock,
    /// The build or the run failed
    Error { message: String },
    /// The generator refused the spec, or it exceeds a server bound
    Unsupported { message: String },
}

/// Where the backend's time went
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timing {
    /// Backend wall time, build and search
    pub elapsed: Duration,
    /// Generating and compiling; zero on a cache hit
    pub compile: Duration,
    /// The GPU container's run, billed at GPU rates
    pub gpu: Duration,
}

/// A finished check, the `200` body of `POST /v1/check` and `GET /v1/jobs/{id}`
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "WireCheckResponse", into = "WireCheckResponse")]
pub struct CheckResponse {
    /// The backend's id for this check
    pub job_id: JobId,
    /// What the check found
    pub outcome: Outcome,
    /// Where the time went
    pub timing: Timing,
    /// The compiled model came from the cache
    pub cached: bool,
    /// The GPU's name, `None` when nothing ran on a GPU
    pub gpu_model: Option<String>,
    /// Reserved for counterexample traces
    pub trace: Option<Vec<String>>,
    /// The generator's notes, as it printed them after `note: `: ASSUMEs it could not evaluate,
    /// PROPERTY entries `--skip-liveness` left unchecked, and the like
    pub notes: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum WireStatus {
    Ok,
    Invariant,
    Deadlock,
    Error,
    Unsupported,
}

impl WireStatus {
    fn name(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Invariant => "invariant",
            Self::Deadlock => "deadlock",
            Self::Error => "error",
            Self::Unsupported => "unsupported",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct WireCheckResponse {
    status: WireStatus,
    job_id: JobId,
    distinct: Option<u64>,
    generated: Option<u64>,
    depth: Option<u64>,
    elapsed_ms: u64,
    compile_ms: u64,
    gpu_ms: u64,
    cached: bool,
    gpu_model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    invariant_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    trace: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    notes: Vec<String>,
}

impl TryFrom<WireCheckResponse> for CheckResponse {
    type Error = ProtocolError;

    fn try_from(w: WireCheckResponse) -> Result<Self, ProtocolError> {
        let status = w.status.name();
        let need = |v: Option<u64>, field| v.ok_or(ProtocolError::MissingField { status, field });
        let refuse = |present: bool, field| {
            if present {
                Err(ProtocolError::UnexpectedField { status, field })
            } else {
                Ok(())
            }
        };
        let outcome = match w.status {
            WireStatus::Ok => Outcome::Ok(Counts {
                distinct: need(w.distinct, "distinct")?,
                generated: need(w.generated, "generated")?,
                depth: need(w.depth, "depth")?,
            }),
            WireStatus::Invariant => Outcome::Invariant {
                name: w
                    .invariant_name
                    .clone()
                    .ok_or(ProtocolError::MissingField {
                        status,
                        field: "invariant_name",
                    })?,
            },
            WireStatus::Deadlock => Outcome::Deadlock,
            WireStatus::Error => Outcome::Error {
                message: w.error.clone().ok_or(ProtocolError::MissingField {
                    status,
                    field: "error",
                })?,
            },
            WireStatus::Unsupported => Outcome::Unsupported {
                message: w.error.clone().ok_or(ProtocolError::MissingField {
                    status,
                    field: "error",
                })?,
            },
        };
        if !matches!(w.status, WireStatus::Ok) {
            refuse(
                w.distinct.is_some() || w.generated.is_some() || w.depth.is_some(),
                "distinct",
            )?;
        }
        refuse(
            !matches!(w.status, WireStatus::Invariant) && w.invariant_name.is_some(),
            "invariant_name",
        )?;
        refuse(
            !matches!(w.status, WireStatus::Error | WireStatus::Unsupported) && w.error.is_some(),
            "error",
        )?;
        if w.notes.len() > MAX_NOTES {
            return Err(ProtocolError::TooManyNotes(w.notes.len()));
        }
        if let Some(n) = w.notes.iter().map(|n| n.chars().count()).max()
            && n > MAX_NOTE_CHARS
        {
            return Err(ProtocolError::NoteTooLong(n));
        }
        Ok(Self {
            job_id: w.job_id,
            outcome,
            timing: Timing {
                elapsed: Duration::from_millis(w.elapsed_ms),
                compile: Duration::from_millis(w.compile_ms),
                gpu: Duration::from_millis(w.gpu_ms),
            },
            cached: w.cached,
            gpu_model: w.gpu_model,
            trace: w.trace,
            notes: w.notes,
        })
    }
}

impl From<CheckResponse> for WireCheckResponse {
    fn from(r: CheckResponse) -> Self {
        let ms = |d: Duration| u64::try_from(d.as_millis()).unwrap_or(u64::MAX);
        let (status, counts, invariant_name, error) = match r.outcome {
            Outcome::Ok(c) => (WireStatus::Ok, Some(c), None, None),
            Outcome::Invariant { name } => (WireStatus::Invariant, None, Some(name), None),
            Outcome::Deadlock => (WireStatus::Deadlock, None, None, None),
            Outcome::Error { message } => (WireStatus::Error, None, None, Some(message)),
            Outcome::Unsupported { message } => {
                (WireStatus::Unsupported, None, None, Some(message))
            }
        };
        Self {
            status,
            job_id: r.job_id,
            distinct: counts.map(|c| c.distinct),
            generated: counts.map(|c| c.generated),
            depth: counts.map(|c| c.depth),
            elapsed_ms: ms(r.timing.elapsed),
            compile_ms: ms(r.timing.compile),
            gpu_ms: ms(r.timing.gpu),
            cached: r.cached,
            gpu_model: r.gpu_model,
            invariant_name,
            error,
            trace: r.trace,
            notes: r.notes,
        }
    }
}

/// The only `state` a `202` body has
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PendingState {
    /// The job is queued or running
    Pending,
}

/// A `202` body: the check is still running and `job_id` is to be polled
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobAccepted {
    /// The job to poll with `GET /v1/jobs/{job_id}`
    pub job_id: JobId,
    /// Always `pending`
    pub state: PendingState,
    /// How long to wait before polling
    pub poll_after_ms: u64,
}

/// The `GET /v1/health` body
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Health {
    /// `ok` when the component is up
    pub status: String,
    /// The protocol version it speaks
    pub protocol: u32,
    /// `gateway` (the Worker) or `backend` (Modal)
    pub component: String,
    /// The git revision the backend image was built from
    #[serde(default)]
    pub generator_version: Option<String>,
}

/// The `code` of a non-2xx response
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    BadRequest,
    Unauthorized,
    NotFound,
    MethodNotAllowed,
    PayloadTooLarge,
    RateLimited,
    TooManyInFlight,
    BudgetExhausted,
    GlobalBudgetExhausted,
    Misconfigured,
    Internal,
    UpstreamError,
    UpstreamTimeout,
    /// A code newer than this client
    #[serde(other)]
    Other,
}

/// The `error` object of a non-2xx response
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorDetail {
    /// What went wrong, as a code
    pub code: ErrorCode,
    /// What went wrong, for people
    pub message: String,
}

/// The body of every non-2xx response
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorBody {
    /// The failure
    pub error: ErrorDetail,
}
