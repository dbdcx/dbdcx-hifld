//! GET requests, their retries and errors.

use dbdcx::Error;
use dbdcx::functions::HostContext;
use dbdcx::runtime::http::{Request, ResponseStream};
use dbdcx::runtime::logging::{self, Level};
use serde_json::json;

/// How often a request is sent if the server fails. There is no pause between them: extensions have no timer.
const ATTEMPTS: usize = 3;
/// The characters of a response that an error shows
const EXCERPT: usize = 300;

/// Adds an event to the log of the host, for those who run it.
pub fn log(level: Level, topic: &str, json: serde_json::Value) {
    logging::log(level, topic, &json.to_string());
}

/// The scheme and the host of a URL.
fn origin(url: &str) -> &str {
    let host = url.find("://").map_or(0, |at| at + 3);
    let end = url[host..].find(['/', '?', '#']).map_or(url.len(), |at| host + at);
    &url[..end]
}

/// The start of a text for an error.
fn excerpt(bytes: &[u8]) -> String {
    let start = &bytes[..bytes.len().min(EXCERPT * 4)];
    String::from_utf8_lossy(start).chars().take(EXCERPT).collect()
}

/// Sends a request and returns when the body of a successful response begins.
pub async fn send(
    host: HostContext,
    method: &str,
    url: &str,
    headers: &[(String, String)],
) -> Result<ResponseStream, Error> {
    let mut attempts = 1;
    loop {
        let request = Request {
            method: method.into(),
            headers: headers.to_vec(),
            url: url.into(),
            ..Request::default()
        };
        let mut response = match host.http_stream(request).await {
            Ok(response) => response,
            Err(error) if error.0.ends_with("denied") => {
                let origin = origin(url);
                return Err(Error::new(format!(
                    "{}: grant the origin {origin} to the function",
                    error.0
                )));
            }
            Err(_) if attempts < ATTEMPTS => {
                attempts += 1;
                continue;
            }
            Err(error) => return Err(Error::new(format!("{}: {url}", error.0))),
        };
        let status = response.status;
        if (200..300).contains(&status) {
            return Ok(response);
        }
        if matches!(status, 500 | 502 | 503 | 504) && attempts < ATTEMPTS {
            attempts += 1;
            log(Level::Trace, "retry", json!({"url": url, "status": status}));
            continue;
        }
        let body = response.next().await.ok().flatten().unwrap_or_default();
        return Err(Error::new(format!("HTTP {status} from {url}: {}", excerpt(&body))));
    }
}

/// The bytes `start..end` of a file.
pub async fn get_range(host: HostContext, url: &str, start: u64, end: u64) -> Result<Vec<u8>, Error> {
    let range = ("Range".into(), format!("bytes={start}-{}", end - 1));
    let mut response = send(host, "GET", url, &[range]).await?;
    let mut body = Vec::new();
    while let Some(piece) = response.next().await? {
        body.extend_from_slice(&piece);
    }
    if body.len() as u64 != end - start {
        return Err(Error::new(format!("{url} did not return the range that was asked for")));
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls() {
        assert_eq!(origin("https://a.example:8080/b?c"), "https://a.example:8080");
        assert_eq!(origin("https://a.example?c=/"), "https://a.example");
        assert_eq!(excerpt("ü".repeat(500).as_bytes()), "ü".repeat(300));
    }
}
