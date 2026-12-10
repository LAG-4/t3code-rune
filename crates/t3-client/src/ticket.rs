//! WebSocket tickets: bearer clients mint a short-lived, single-use ticket over HTTP, then
//! connect with `?wsTicket=`. The desktop server does not accept the bearer header on the
//! upgrade itself, while older servers only accept the header; both paths are supported.

use std::time::Duration;

use serde_json::Value;

#[derive(Debug)]
pub enum TicketError {
    /// The environment rejected the credential.
    Auth(String),
    /// No ticket could be issued; the caller falls back to the bearer header.
    Other(String),
}

/// The HTTP endpoint that issues tickets, derived from the socket URL.
pub fn ticket_endpoint(socket_url: &str) -> Result<String, String> {
    let mut url = url::Url::parse(socket_url).map_err(|error| error.to_string())?;
    let scheme = match url.scheme() {
        "ws" => "http",
        "wss" => "https",
        "http" => "http",
        "https" => "https",
        other => return Err(format!("Unsupported scheme `{other}`")),
    };
    url.set_scheme(scheme)
        .map_err(|_| "Invalid URL".to_owned())?;
    url.set_path("/api/auth/websocket-ticket/rpc");
    url.set_query(None);
    url.set_fragment(None);
    Ok(url.to_string())
}

/// Mints a ticket with a blocking HTTP request; call from `spawn_blocking`.
pub fn mint_ticket(socket_url: &str, token: &str) -> Result<String, TicketError> {
    let endpoint = ticket_endpoint(socket_url).map_err(TicketError::Other)?;
    let response = ureq::post(&endpoint)
        .timeout(Duration::from_secs(10))
        .set("Authorization", &format!("Bearer {token}"))
        .set("Content-Type", "application/json")
        .send_json(serde_json::json!({}));
    match response {
        Ok(response) => {
            let value: Value = response
                .into_json()
                .map_err(|error| TicketError::Other(error.to_string()))?;
            value
                .get("ticket")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .ok_or_else(|| TicketError::Other("the ticket response had no ticket".to_owned()))
        }
        Err(ureq::Error::Status(401 | 403, _)) => Err(TicketError::Auth(
            "The server rejected this token".to_owned(),
        )),
        Err(error) => Err(TicketError::Other(error.to_string())),
    }
}

/// Adds the issued ticket to a socket URL.
pub fn with_ticket(socket_url: &str, ticket: &str) -> Result<String, String> {
    let mut url = url::Url::parse(socket_url).map_err(|error| error.to_string())?;
    url.query_pairs_mut().append_pair("wsTicket", ticket);
    Ok(url.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ticket_endpoint_replaces_the_socket_path() {
        assert_eq!(
            ticket_endpoint("ws://127.0.0.1:3773/ws?clientSurface=desktop&orchestrationProtocol=2")
                .unwrap(),
            "http://127.0.0.1:3773/api/auth/websocket-ticket/rpc"
        );
        assert_eq!(
            ticket_endpoint("wss://example.test/ws?wsTicket=old").unwrap(),
            "https://example.test/api/auth/websocket-ticket/rpc"
        );
    }

    #[test]
    fn a_ticket_is_appended_to_the_socket_query() {
        let url = with_ticket(
            "ws://127.0.0.1:3773/ws?clientSurface=desktop&orchestrationProtocol=2",
            "abc",
        )
        .unwrap();
        assert!(url.contains("wsTicket=abc"));
        assert!(url.contains("orchestrationProtocol=2"));
    }
}
