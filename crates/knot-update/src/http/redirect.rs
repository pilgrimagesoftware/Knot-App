//! Which addresses a request or redirect hop may go to.

use ureq::http::Uri;

use crate::error::NetworkError;

/// The schemes a transport may request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Schemes {
    HttpsOnly,
    /// Tests only: plain HTTP to the loopback server, HTTPS elsewhere.
    #[cfg(test)]
    LoopbackHttp,
}

/// `url` if `schemes` allows requesting it.
pub(super) fn check(url: &str, schemes: Schemes) -> Result<String, NetworkError> {
    let insecure = || NetworkError::InsecureUrl(url.to_owned());
    let uri: Uri = url.parse().map_err(|_| insecure())?;
    let allowed = match (uri.scheme_str(), schemes) {
        (Some("https"), _) => uri.host().is_some(),
        #[cfg(test)]
        (Some("http"), Schemes::LoopbackHttp) => uri.host() == Some("127.0.0.1"),
        _ => false,
    };
    if allowed {
        Ok(url.to_owned())
    }
    else {
        Err(insecure())
    }
}

/// The absolute address a `Location` header points to from `current`.
///
/// An absolute `Location` is used as is (and then checked like any URL);
/// an absolute path keeps `current`'s scheme and host. Anything else (a
/// relative path, a scheme-relative `//host`) is refused: neither GitHub
/// nor its asset host sends one.
pub(super) fn resolve(current: &str, location: &str) -> Result<String, NetworkError> {
    if location.contains("://") {
        return Ok(location.to_owned());
    }
    if !location.starts_with('/') || location.starts_with("//") {
        return Err(NetworkError::BadRedirect);
    }
    let uri: Uri = current.parse().map_err(|_| NetworkError::BadRedirect)?;
    let (Some(scheme), Some(authority)) = (uri.scheme_str(), uri.authority())
    else {
        return Err(NetworkError::BadRedirect);
    };
    Ok(format!("{scheme}://{authority}{location}"))
}
