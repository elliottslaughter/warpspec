//! `warpspec check --remote`: bundles the spec with its local modules, checks it on the warpspec
//! remote GPU service (`remote/PROTOCOL.md`) and maps the service's answer onto the verdicts,
//! report and exit codes of a local check
//!
//! The service checks safety only and sends TLC's totals without a counterexample trace. Its
//! address comes from `--remote-url` or `WARPSPEC_REMOTE_URL` and its key from
//! `WARPSPEC_API_KEY`; no default address is built in

use std::path::PathBuf;
use std::time::{Duration, Instant};

use warpspec_remote_client::client::{KEY_ENV, URL_ENV};
use warpspec_remote_client::protocol::{CompactBuckets, ErrorCode, IntBits, Slots};
use warpspec_remote_client::{
    ApiKey, BaseUrl, CheckOptions, CheckResponse, GpuTier, Outcome, RemoteClient, RemoteConfig,
    RemoteError, bundle,
};

use crate::check::Inputs;
use crate::generator::sort_notes;
use crate::outcome::{Stats, Stop, StopKind, Verdict, parse_generator_failure, remote_run_error};
use crate::report::{Draft, Report};

/// `--gpu-tier`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum Tier {
    /// NVIDIA L40S, 48 GB
    #[default]
    L40s,
    /// NVIDIA H100, 80 GB
    H100,
}

impl From<Tier> for GpuTier {
    fn from(t: Tier) -> Self {
        match t {
            Tier::L40s => Self::L40s,
            Tier::H100 => Self::H100,
        }
    }
}

/// A remote check as the command line asked for it, before the protocol's bounds are applied
pub struct RemoteCheck {
    pub spec: PathBuf,
    pub cfg: Option<PathBuf>,
    /// `--remote-url`; `WARPSPEC_REMOTE_URL` when `None`
    pub url: Option<String>,
    pub tier: Tier,
    pub skip_liveness: bool,
    pub int_bits: Option<u32>,
    pub slots: Option<u64>,
    pub compact: Option<u64>,
    /// Progress lines on stderr
    pub progress: bool,
}

/// Runs a whole remote check; every failure ends up as the report's verdict
pub fn run(check: RemoteCheck) -> Report {
    let start = Instant::now();
    let mut draft = Draft::new(Some(&check.spec));
    let verdict = run_into(&check, &mut draft).unwrap_or_else(Verdict::Stopped);
    draft.timings.total_s = start.elapsed().as_secs_f64();
    Report { draft, verdict }
}

fn run_into(check: &RemoteCheck, draft: &mut Draft) -> Result<Verdict, Stop> {
    let usage = |m: String| Stop::new(StopKind::Usage, m);
    let inputs = Inputs::resolve(&check.spec, check.cfg.as_deref())?;
    draft.spec = Some(inputs.spec.clone());
    draft.cfg = Some(inputs.cfg.clone());
    draft.backend = Some("remote");
    draft.device = Some("the remote service".to_string());

    let config = config(check.url.as_deref())?;
    let options = options(check)?;
    // a config found beside the spec goes through the bundler's own lookup, which refuses one that
    // resolves outside the spec's directory; only a config the user named may live elsewhere
    let cfg = check.cfg.as_ref().map(|_| inputs.cfg.as_path());
    let req = bundle(&inputs.spec, cfg, options).map_err(|e| usage(format!("{e:#}")))?;
    if check.progress {
        eprintln!(
            "warpspec: sending {} files ({} bytes) to {}",
            req.files().len(),
            req.body_len(),
            config.base_url
        );
    }

    let resp = RemoteClient::new(config).check(&req).map_err(refused)?;
    draft.runner = serde_json::to_value(&resp).ok();
    record(&resp, draft);
    if check.progress {
        for n in draft.notes.iter().chain(&draft.unchecked_assumptions) {
            eprintln!("warpspec: note: {n}");
        }
    }
    Ok(verdict(resp.outcome))
}

/// The gateway from `--remote-url` or the environment, and the key from the environment
fn config(url: Option<&str>) -> Result<RemoteConfig, Stop> {
    let usage = |m: String| Stop::new(StopKind::Usage, m);
    let url = match url {
        Some(u) => u.to_string(),
        None => std::env::var(URL_ENV)
            .ok()
            .filter(|u| !u.trim().is_empty())
            .ok_or_else(|| {
                usage("--remote needs the service's address".to_string()).with_hint(format!(
                    "pass --remote-url or set {URL_ENV}; the warpspec remote service is not hosted yet"
                ))
            })?,
    };
    let base = BaseUrl::parse(&url).map_err(|e| usage(e.to_string()))?;
    let key = match std::env::var(KEY_ENV) {
        Ok(k) if !k.trim().is_empty() => Some(ApiKey::parse(&k).map_err(|e| usage(e.to_string()))?),
        _ => None,
    };
    Ok(RemoteConfig::new(base, key))
}

/// The command line's options within the protocol's bounds
fn options(check: &RemoteCheck) -> Result<CheckOptions, Stop> {
    let bounded = |flag: &str, e: warpspec_remote_client::protocol::ProtocolError| {
        Stop::new(
            StopKind::Usage,
            format!("{flag}: {e} on the remote service"),
        )
    };
    Ok(CheckOptions {
        skip_liveness: check.skip_liveness,
        compact_buckets: check
            .compact
            .map(CompactBuckets::try_from)
            .transpose()
            .map_err(|e| bounded("--compact", e))?,
        slots: check
            .slots
            .map(Slots::try_from)
            .transpose()
            .map_err(|e| bounded("--slots", e))?,
        int_bits: check
            .int_bits
            .map(|b| IntBits::try_from(u64::from(b)))
            .transpose()
            .map_err(|e| bounded("--int-bits", e))?,
        gpu_tier: check.tier.into(),
    })
}

/// A refusal or a failure to reach the service, with what to do about it
fn refused(e: color_eyre::eyre::Report) -> Stop {
    let stop = Stop::new(StopKind::Remote, format!("{e:#}"));
    let Some(err) = e.downcast_ref::<RemoteError>() else {
        return stop;
    };
    let retry = |after: &Option<Duration>| match after {
        Some(d) => format!("retry in {} s", d.as_secs()),
        None => "retry later".to_string(),
    };
    match err {
        RemoteError::Gateway {
            code: ErrorCode::Unauthorized,
            ..
        } => stop.with_hint(format!("set {KEY_ENV} to a key the service accepts")),
        RemoteError::Gateway {
            code:
                ErrorCode::RateLimited
                | ErrorCode::TooManyInFlight
                | ErrorCode::BudgetExhausted
                | ErrorCode::GlobalBudgetExhausted,
            retry_after,
            ..
        } => stop.with_hint(retry(retry_after)),
        RemoteError::Gateway {
            code: ErrorCode::PayloadTooLarge,
            ..
        } => stop.with_hint("the spec and its local modules must fit in 512 KiB"),
        RemoteError::Transport(_) | RemoteError::Timeout(_) => {
            stop.with_hint("check the address, or run locally without --remote")
        }
        _ => stop,
    }
}

/// What the service reported besides the verdict
fn record(resp: &CheckResponse, draft: &mut Draft) {
    // the generator's notes, sorted as a local check sorts them, so the report names the ASSUMEs
    // and PROPERTY entries the remote check left unchecked
    let (unchecked, notes) = sort_notes(resp.notes.iter().cloned());
    draft.unchecked_assumptions = unchecked;
    draft.notes.extend(notes);
    if let Some(gpu) = &resp.gpu_model {
        draft.device = Some(format!("{gpu} (remote)"));
    }
    let t = resp.timing;
    draft.timings.build_s = t.compile.as_secs_f64();
    draft.timings.run_s = t.gpu.as_secs_f64();
    let build = if resp.cached {
        "a cached build".to_string()
    } else {
        format!("a {:.1} s build", t.compile.as_secs_f64())
    };
    draft.notes.push(format!(
        "remote job {}: {build}, {:.1} s on the GPU, {:.1} s on the service",
        resp.job_id,
        t.gpu.as_secs_f64(),
        t.elapsed.as_secs_f64()
    ));
}

/// The verdict a local check would give for the same result
fn verdict(outcome: Outcome) -> Verdict {
    match outcome {
        Outcome::Ok(c) => Verdict::Passed(Stats {
            distinct: c.distinct,
            generated: c.generated,
            depth: c.depth,
            search: None,
        }),
        Outcome::Invariant { name } => Verdict::Violated { property: name },
        Outcome::Deadlock => Verdict::Deadlock,
        Outcome::Error { message } => remote_run_error(&message),
        // the service sends the generator's report as it printed it, or a bound it applies
        Outcome::Unsupported { message } => parse_generator_failure(&message),
    }
}
