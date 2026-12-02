//! Client for `warpspec check --remote`: bundles a TLA+ spec with the local modules it needs
//! and checks it on the warpspec remote GPU service (`remote/PROTOCOL.md`)
//!
//! ```no_run
//! use warpspec_remote_client::{CheckOptions, RemoteClient, bundle};
//!
//! let req = bundle(std::path::Path::new("Spec.tla"), None, CheckOptions::default())?;
//! let resp = RemoteClient::from_env()?.check(&req)?;
//! println!("{:?}", resp.outcome);
//! # Ok::<(), eyre::Report>(())
//! ```

pub mod bundle;
pub mod client;
pub mod protocol;

pub use bundle::{BundleError, BundleLimits, bundle, bundle_with_limits};
pub use client::{ApiKey, BaseUrl, JobState, RemoteClient, RemoteConfig, RemoteError};
pub use protocol::{
    CheckOptions, CheckRequest, CheckResponse, Counts, FileName, GpuTier, JobId, ModuleName,
    Outcome, Timing,
};
