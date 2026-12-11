//! The real [`Transport`]: blocking HTTPS through `ureq`.
//!
//! Redirects are followed here rather than by `ureq`, so every hop is
//! checked before it is requested: HTTPS only, at most
//! [`MAX_REDIRECTS`] (design D2). Release assets redirect from
//! `github.com` to `objects.githubusercontent.com`.

use semver::Version;

use crate::consts::{CONNECT_TIMEOUT, MAX_REDIRECTS, REQUEST_TIMEOUT, RESPONSE_TIMEOUT};
use crate::error::{NetworkError, Result};
use crate::transport::{Body, Transport};

mod redirect;

use redirect::Schemes;

/// Fetches over HTTPS, sending `User-Agent: Knot/<version>` and nothing
/// else that identifies the user.
#[derive(Debug, Clone)]
pub struct HttpTransport {
    agent:   ureq::Agent,
    schemes: Schemes,
}

impl HttpTransport {
    /// A transport for the running app, `app_version` in its user agent.
    #[must_use]
    pub fn new(app_version: &Version) -> Self {
        Self::with_schemes(app_version, Schemes::HttpsOnly)
    }

    fn with_schemes(app_version: &Version, schemes: Schemes) -> Self {
        let config = ureq::Agent::config_builder().max_redirects(0)
                                                  .http_status_as_error(false)
                                                  .https_only(schemes == Schemes::HttpsOnly)
                                                  .user_agent(format!("Knot/{app_version}"))
                                                  .timeout_connect(Some(CONNECT_TIMEOUT))
                                                  .timeout_recv_response(Some(RESPONSE_TIMEOUT))
                                                  .timeout_global(Some(REQUEST_TIMEOUT))
                                                  .build();
        Self { agent: config.into(),
               schemes }
    }
}

impl Transport for HttpTransport {
    fn open(&self, url: &str) -> Result<Option<Body>> {
        let mut current = redirect::check(url, self.schemes)?;
        // The first request plus up to MAX_REDIRECTS followed hops.
        for _ in 0..=MAX_REDIRECTS {
            let response = self.agent
                               .get(&current)
                               .call()
                               .map_err(|error| NetworkError::Transport(error.to_string()))?;
            match response.status().as_u16() {
                200 => return Ok(Some(Box::new(response.into_body().into_reader()))),
                404 => return Ok(None),
                301 | 302 | 303 | 307 | 308 => {
                    let location = response.headers()
                                           .get("location")
                                           .and_then(|value| value.to_str().ok())
                                           .ok_or(NetworkError::BadRedirect)?;
                    current =
                        redirect::check(&redirect::resolve(&current, location)?, self.schemes)?;
                }
                status => return Err(NetworkError::Status(status).into()),
            }
        }
        Err(NetworkError::TooManyRedirects.into())
    }
}

#[cfg(test)]
#[path = "http/tests.rs"]
mod tests;
