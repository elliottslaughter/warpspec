//! A blocking HTTP client for the warpspec gateway

use std::fmt;
use std::time::{Duration, Instant};

use eyre::Result;
use serde::de::DeserializeOwned;
use ureq::http::{Response, StatusCode};

use crate::protocol::{
    CheckRequest, CheckResponse, ErrorBody, ErrorCode, Health, JobAccepted, JobId,
};

/// The gateway URL variable
pub const URL_ENV: &str = "WARPSPEC_REMOTE_URL";
/// The API key variable
pub const KEY_ENV: &str = "WARPSPEC_API_KEY";

/// Why a remote call failed
#[derive(Debug, thiserror::Error)]
pub enum RemoteError {
    #[error("{URL_ENV} is not set")]
    NoUrl,
    #[error("{0:?} is not a gateway URL: use https://, or http:// only for localhost")]
    BadUrl(String),
    #[error("{KEY_ENV} must be 1 to 512 visible ASCII characters")]
    BadKey,
    #[error("the gateway did not answer within {0:?}")]
    Timeout(Duration),
    #[error("could not reach the gateway: {0}")]
    Transport(String),
    #[error("the gateway refused the request ({status} {code:?}): {message}")]
    Gateway {
        status: u16,
        code: ErrorCode,
        message: String,
        retry_after: Option<Duration>,
    },
    #[error("the gateway answered {status} with a body outside the protocol: {detail}")]
    InvalidResponse { status: u16, detail: String },
    #[error("job {job_id} was still running after {waited:?}")]
    JobTimeout { job_id: JobId, waited: Duration },
}

/// A gateway base URL: `https://...`, or `http://` to a loopback host, with no trailing slash
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BaseUrl(String);

impl BaseUrl {
    /// Parses a gateway URL, refusing plain HTTP anywhere but loopback so a key is never sent in
    /// the clear
    pub fn parse(s: &str) -> Result<Self, RemoteError> {
        let s = s.trim().trim_end_matches('/');
        let bad = || RemoteError::BadUrl(s.to_owned());
        if s.chars().any(|c| c.is_whitespace() || c.is_control()) || s.contains(['?', '#']) {
            return Err(bad());
        }
        let rest = if let Some(r) = s.strip_prefix("https://") {
            r
        } else if let Some(r) = s.strip_prefix("http://") {
            let authority = r.split('/').next().unwrap_or_default();
            let loopback = ["localhost", "127.0.0.1", "[::1]"].iter().any(|h| {
                authority == *h
                    || authority
                        .strip_prefix(h)
                        .and_then(|p| p.strip_prefix(':'))
                        .is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
            });
            if !loopback {
                return Err(bad());
            }
            r
        } else {
            return Err(bad());
        };
        if rest.is_empty() || rest.starts_with('/') {
            return Err(bad());
        }
        Ok(Self(s.to_owned()))
    }

    fn join(&self, path: &str) -> String {
        format!("{}{path}", self.0)
    }
}

impl fmt::Display for BaseUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// An API key, never printed
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(String);

impl ApiKey {
    /// Parses a key: 1 to 512 visible ASCII characters, so it fits a header
    pub fn parse(s: &str) -> Result<Self, RemoteError> {
        let s = s.trim();
        if s.is_empty() || s.len() > 512 || !s.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(RemoteError::BadKey);
        }
        Ok(Self(s.to_owned()))
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey(<redacted>)")
    }
}

/// Where and how to reach the gateway
#[derive(Clone, Debug)]
pub struct RemoteConfig {
    /// The gateway
    pub base_url: BaseUrl,
    /// The key sent as a bearer token, when the gateway needs one
    pub api_key: Option<ApiKey>,
    /// How long one HTTP request may take; above the gateway's own upstream timeout
    pub request_timeout: Duration,
    /// How long `check` keeps polling a job that outlasts one request
    pub max_wait: Duration,
}

impl RemoteConfig {
    /// The default timeouts for `base_url`
    pub fn new(base_url: BaseUrl, api_key: Option<ApiKey>) -> Self {
        Self {
            base_url,
            api_key,
            request_timeout: Duration::from_secs(150),
            max_wait: Duration::from_secs(15 * 60),
        }
    }

    /// Reads `WARPSPEC_REMOTE_URL` and, when set, `WARPSPEC_API_KEY`
    pub fn from_env() -> Result<Self> {
        let url = std::env::var(URL_ENV).map_err(|_| RemoteError::NoUrl)?;
        let key = match std::env::var(KEY_ENV) {
            Ok(k) if !k.trim().is_empty() => Some(ApiKey::parse(&k)?),
            _ => None,
        };
        Ok(Self::new(BaseUrl::parse(&url)?, key))
    }
}

/// A job's state as one poll saw it
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JobState {
    /// Finished
    Done(Box<CheckResponse>),
    /// Still running
    Pending(JobAccepted),
}

/// A client for one gateway
pub struct RemoteClient {
    agent: ureq::Agent,
    config: RemoteConfig,
}

impl RemoteClient {
    /// A client for `config`
    pub fn new(config: RemoteConfig) -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(config.request_timeout))
            .http_status_as_error(false)
            .user_agent(concat!(
                "warpspec-remote-client/",
                env!("CARGO_PKG_VERSION")
            ))
            .build()
            .into();
        Self { agent, config }
    }

    /// A client configured from the environment (`RemoteConfig::from_env`)
    pub fn from_env() -> Result<Self> {
        Ok(Self::new(RemoteConfig::from_env()?))
    }

    /// Asks the gateway whether it is up
    pub fn health(&self) -> Result<Health> {
        let resp = self.send(self.agent.get(self.config.base_url.join("/v1/health")))?;
        Ok(decode_ok(resp)?)
    }

    /// Runs a check, polling its job until it finishes or `max_wait` passes
    pub fn check(&self, req: &CheckRequest) -> Result<CheckResponse> {
        let start = Instant::now();
        let mut state = self.submit(req)?;
        loop {
            match state {
                JobState::Done(r) => return Ok(*r),
                JobState::Pending(p) => {
                    let wait = Duration::from_millis(p.poll_after_ms)
                        .clamp(Duration::from_millis(200), Duration::from_secs(10));
                    if start.elapsed() + wait > self.config.max_wait {
                        return Err(RemoteError::JobTimeout {
                            job_id: p.job_id,
                            waited: start.elapsed(),
                        }
                        .into());
                    }
                    std::thread::sleep(wait);
                    state = match self.job(&p.job_id) {
                        Ok(next) => next,
                        // the gateway throttles polls; the job is still running, so wait as told
                        Err(e) => match poll_throttled(&e) {
                            Some(after) => JobState::Pending(JobAccepted {
                                poll_after_ms: u64::try_from(after.as_millis()).unwrap_or(u64::MAX),
                                ..p
                            }),
                            None => return Err(e),
                        },
                    };
                }
            }
        }
    }

    /// Submits a check once, without polling
    pub fn submit(&self, req: &CheckRequest) -> Result<JobState> {
        let body = serde_json::to_vec(req)?;
        let call = self
            .authed(self.agent.post(self.config.base_url.join("/v1/check")))
            .header("content-type", "application/json");
        let resp = call.send(&body[..]).map_err(|e| self.transport(e))?;
        Ok(decode_job(resp)?)
    }

    /// Polls a job once
    pub fn job(&self, id: &JobId) -> Result<JobState> {
        // a JobId holds only [A-Za-z0-9_-], so it needs no escaping in a path
        let resp = self.send(
            self.authed(
                self.agent
                    .get(self.config.base_url.join(&format!("/v1/jobs/{id}"))),
            ),
        )?;
        Ok(decode_job(resp)?)
    }

    fn authed<B>(&self, call: ureq::RequestBuilder<B>) -> ureq::RequestBuilder<B> {
        match &self.config.api_key {
            Some(k) => call.header("authorization", format!("Bearer {}", k.0)),
            None => call,
        }
    }

    fn send(
        &self,
        call: ureq::RequestBuilder<ureq::typestate::WithoutBody>,
    ) -> Result<Response<ureq::Body>, RemoteError> {
        call.call().map_err(|e| self.transport(e))
    }

    fn transport(&self, e: ureq::Error) -> RemoteError {
        match e {
            ureq::Error::Timeout(_) => RemoteError::Timeout(self.config.request_timeout),
            ureq::Error::Io(io) if io.kind() == std::io::ErrorKind::TimedOut => {
                RemoteError::Timeout(self.config.request_timeout)
            }
            e => RemoteError::Transport(e.to_string()),
        }
    }
}

fn body_text(resp: &mut Response<ureq::Body>) -> Result<String, RemoteError> {
    let status = resp.status().as_u16();
    resp.body_mut().read_to_string().map_err(|e| match e {
        ureq::Error::Timeout(_) => RemoteError::Transport("timed out reading the response".into()),
        e => RemoteError::InvalidResponse {
            status,
            detail: e.to_string(),
        },
    })
}

fn parse<T: DeserializeOwned>(status: u16, text: &str) -> Result<T, RemoteError> {
    serde_json::from_str(text).map_err(|e| RemoteError::InvalidResponse {
        status,
        detail: e.to_string(),
    })
}

/// How long to wait when the gateway refused a poll as too frequent
fn poll_throttled(e: &eyre::Report) -> Option<Duration> {
    match e.downcast_ref::<RemoteError>()? {
        RemoteError::Gateway {
            code: ErrorCode::RateLimited,
            retry_after,
            ..
        } => Some(retry_after.unwrap_or(Duration::from_secs(1))),
        _ => None,
    }
}

/// The gateway's refusal, from a non-2xx response
fn refusal(mut resp: Response<ureq::Body>) -> RemoteError {
    let status = resp.status().as_u16();
    let retry_after = resp
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse().ok())
        .map(Duration::from_secs);
    match body_text(&mut resp).and_then(|t| parse::<ErrorBody>(status, &t)) {
        Ok(b) => RemoteError::Gateway {
            status,
            code: b.error.code,
            message: b.error.message,
            retry_after,
        },
        Err(e) => e,
    }
}

fn decode_ok<T: DeserializeOwned>(mut resp: Response<ureq::Body>) -> Result<T, RemoteError> {
    let status = resp.status();
    if status != StatusCode::OK {
        return Err(refusal(resp));
    }
    parse(status.as_u16(), &body_text(&mut resp)?)
}

fn decode_job(mut resp: Response<ureq::Body>) -> Result<JobState, RemoteError> {
    let status = resp.status();
    match status {
        StatusCode::OK => Ok(JobState::Done(Box::new(parse(
            200,
            &body_text(&mut resp)?,
        )?))),
        StatusCode::ACCEPTED => Ok(JobState::Pending(parse(202, &body_text(&mut resp)?)?)),
        _ if status.is_success() => Err(RemoteError::InvalidResponse {
            status: status.as_u16(),
            detail: "unexpected success status".into(),
        }),
        _ => Err(refusal(resp)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_url_needs_tls_off_loopback() {
        assert_eq!(
            BaseUrl::parse("https://w.example.dev/")
                .unwrap()
                .join("/v1/health"),
            "https://w.example.dev/v1/health"
        );
        assert!(BaseUrl::parse("http://127.0.0.1:8787").is_ok());
        assert!(BaseUrl::parse("http://localhost").is_ok());
        assert!(BaseUrl::parse("http://[::1]:9").is_ok());
        for bad in [
            "http://w.example.dev",
            "http://127.0.0.1.evil.dev",
            "ftp://x",
            "https://",
            "https://a b",
            "https://x/?q",
        ] {
            assert!(BaseUrl::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn api_key_is_redacted() {
        let k = ApiKey::parse("sk-secret").unwrap();
        assert_eq!(format!("{k:?}"), "ApiKey(<redacted>)");
        assert!(ApiKey::parse("has space").is_err());
    }
}
