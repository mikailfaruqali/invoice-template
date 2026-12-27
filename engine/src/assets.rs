use std::{
    fs,
    path::PathBuf,
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};

use fagus::ResourceLoader;

const FETCH_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_DOWNLOAD_BYTES: u64 = 32 << 20;
const PARALLEL_DOWNLOADS: usize = 8;

#[cfg(target_os = "macos")]
const ROOT_CERTIFICATES: ureq::tls::RootCerts = ureq::tls::RootCerts::WebPki;
#[cfg(not(target_os = "macos"))]
const ROOT_CERTIFICATES: ureq::tls::RootCerts = ureq::tls::RootCerts::PlatformVerifier;

/// Loads local files by absolute path or `file:` URL, and web resources over HTTP.
pub struct Assets {
    agent: OnceLock<ureq::Agent>,
    deadline: Instant,
}

impl Assets {
    pub fn new(timeout: Duration) -> Self {
        Self { agent: OnceLock::new(), deadline: Instant::now() + timeout }
    }

    fn fetch(&self, url: &str) -> Option<Vec<u8>> {
        let remaining = self.deadline.checked_duration_since(Instant::now())?;
        let agent = self.agent.get_or_init(|| {
            // Ring needs no CMake or assembler, which keeps the engine easy to build for every system.
            #[allow(deprecated)]
            let tls = ureq::tls::TlsConfig::builder()
                .root_certs(ROOT_CERTIFICATES)
                .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
                .build();
            ureq::Agent::config_builder().tls_config(tls).user_agent("invoice-pdf").build().new_agent()
        });

        let mut response = agent.get(url).config().timeout_global(Some(remaining.min(FETCH_TIMEOUT))).build().call().ok()?;
        response.body_mut().with_config().limit(MAX_DOWNLOAD_BYTES).read_to_vec().ok()
    }
}

impl ResourceLoader for Assets {
    fn load(&self, url: &str) -> Option<Vec<u8>> {
        let url = url.trim();
        if is_web_url(url) {
            return self.fetch(url.split('#').next().unwrap_or(url));
        }
        local_candidates(url).into_iter().find_map(|path| fs::read(path).ok())
    }

    fn load_many(&self, urls: &[&str]) -> Vec<Option<Vec<u8>>> {
        let mut found = Vec::with_capacity(urls.len());
        for batch in urls.chunks(PARALLEL_DOWNLOADS) {
            if !batch.iter().any(|url| is_web_url(url.trim())) {
                found.extend(batch.iter().map(|url| self.load(url)));
                continue;
            }
            std::thread::scope(|scope| {
                let loads: Vec<_> = batch.iter().map(|url| scope.spawn(|| self.load(url))).collect();
                found.extend(loads.into_iter().map(|load| load.join().ok().flatten()));
            });
        }
        found
    }
}

fn is_web_url(url: &str) -> bool {
    let lower = url.get(..8).unwrap_or(url).to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

fn is_drive_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() > 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && matches!(bytes[2], b'/' | b'\\')
}

/// The files a reference can mean, the most literal first. Relative references mean none.
fn local_candidates(url: &str) -> Vec<PathBuf> {
    let path = match url.get(..5) {
        Some(scheme) if scheme.eq_ignore_ascii_case("file:") => {
            let path = &url[5..];
            let path = path.strip_prefix("//").map_or(path, |rest| rest.strip_prefix("localhost").unwrap_or(rest));
            match path.strip_prefix('/') {
                Some(rest) if is_drive_path(rest) => rest,
                _ => path,
            }
        }
        _ => url,
    };
    if !is_drive_path(path) && (!path.starts_with('/') || path.starts_with("//")) {
        return Vec::new();
    }

    let bare = path.split(['?', '#']).next().unwrap_or(path);
    let mut candidates = vec![path.to_string(), bare.to_string(), percent_decode(bare)];
    candidates.dedup();
    candidates.into_iter().map(PathBuf::from).collect()
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%').then(|| value.get(i + 1..i + 3).and_then(|hex| u8::from_str_radix(hex, 16).ok())).flatten();
        decoded.push(hex.unwrap_or(bytes[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn last(url: &str) -> Option<String> {
        local_candidates(url).last().map(|path| path.to_string_lossy().into_owned())
    }

    #[test]
    fn finds_local_paths() {
        assert_eq!(last("/var/www/logo.png?v=2").as_deref(), Some("/var/www/logo.png"));
        assert_eq!(last("file:///var/my%20logo.png").as_deref(), Some("/var/my logo.png"));
        assert_eq!(last("file:///C:/site/logo.png").as_deref(), Some("C:/site/logo.png"));
        assert_eq!(last(r"C:\site\logo.png").as_deref(), Some(r"C:\site\logo.png"));
    }

    #[test]
    fn ignores_relative_and_protocol_relative_references() {
        for url in ["logo.png", "../logo.png", "//cdn.test/logo.png", ""] {
            assert_eq!(last(url), None, "{url}");
        }
        assert!(is_web_url("HTTPS://a.test/x") && !is_web_url("/http://"));
    }
}
