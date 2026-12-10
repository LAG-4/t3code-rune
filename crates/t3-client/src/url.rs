//! Socket URL construction for direct connections.

use t3_contracts::ORCHESTRATION_PROTOCOL_VERSION;

/// Accepts `http(s)://`, `ws(s)://`, or a bare `host[:port]` and returns the `/ws` endpoint with
/// the client parameters the server expects. Existing query parameters (and an issued
/// `wsTicket`) are preserved.
pub fn socket_url(base: &str) -> Result<String, String> {
    let trimmed = base.trim();
    if trimmed.is_empty() {
        return Err("Enter a server URL".to_owned());
    }
    let with_scheme = if trimmed.contains("://") {
        trimmed.to_owned()
    } else {
        format!("ws://{trimmed}")
    };
    let mut url = url::Url::parse(&with_scheme).map_err(|error| format!("Invalid URL: {error}"))?;
    match url.scheme() {
        "http" => url.set_scheme("ws").map_err(|_| "Invalid URL".to_owned())?,
        "https" => url
            .set_scheme("wss")
            .map_err(|_| "Invalid URL".to_owned())?,
        "ws" | "wss" => {}
        other => return Err(format!("Unsupported scheme `{other}`")),
    }
    if url.path().is_empty() || url.path() == "/" {
        url.set_path("/ws");
    }
    let mut pairs: Vec<(String, String)> = url
        .query_pairs()
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();
    let protocol = ORCHESTRATION_PROTOCOL_VERSION.to_string();
    for (key, value) in [
        ("clientSurface", "desktop"),
        ("clientDeviceType", "desktop"),
        ("connectionMethod", "direct"),
        ("orchestrationProtocol", protocol.as_str()),
    ] {
        if !pairs.iter().any(|(existing, _)| existing == key) {
            pairs.push((key.to_owned(), value.to_owned()));
        }
    }
    url.query_pairs_mut().clear().extend_pairs(pairs);
    Ok(url.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loopback_origin_becomes_the_direct_socket() {
        let url = socket_url("http://127.0.0.1:3777").unwrap();
        assert_eq!(
            url,
            "ws://127.0.0.1:3777/ws?clientSurface=desktop&clientDeviceType=desktop&connectionMethod=direct&orchestrationProtocol=2"
        );
    }

    #[test]
    fn a_bare_host_gets_ws_and_ws_path() {
        assert_eq!(
            socket_url("localhost:1234").unwrap(),
            "ws://localhost:1234/ws?clientSurface=desktop&clientDeviceType=desktop&connectionMethod=direct&orchestrationProtocol=2"
        );
    }

    #[test]
    fn an_existing_socket_url_keeps_its_ticket() {
        let url = socket_url("wss://example.test/ws?wsTicket=secret").unwrap();
        assert!(url.starts_with("wss://example.test/ws?wsTicket=secret&"));
        assert!(url.contains("connectionMethod=direct"));
    }
}
