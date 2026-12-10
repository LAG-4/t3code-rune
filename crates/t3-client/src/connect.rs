//! Establishing the WebSocket, including the bearer handshake and ticket exchange.

use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Error as WsError;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use crate::ticket::{self, TicketError};

pub type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

#[derive(Debug, Clone)]
pub enum ConnectError {
    /// The environment rejected the credential (or none was given).
    Auth(String),
    Other(String),
}

impl ConnectError {
    pub fn message(&self) -> &str {
        match self {
            ConnectError::Auth(message) | ConnectError::Other(message) => message,
        }
    }
}

/// Opens the socket. Bearer credentials are exchanged for a short-lived WebSocket ticket when the
/// server offers that route; otherwise the credential travels in the Authorization header.
pub async fn connect(url: &str, token: &str) -> Result<Ws, ConnectError> {
    let token = token.trim();
    let mut socket_url = url.to_owned();
    if !token.is_empty() {
        let url_owned = url.to_owned();
        let token_owned = token.to_owned();
        match tokio::task::spawn_blocking(move || ticket::mint_ticket(&url_owned, &token_owned))
            .await
        {
            Ok(Ok(ticket)) => match ticket::with_ticket(url, &ticket) {
                Ok(with_ticket) => socket_url = with_ticket,
                Err(error) => return Err(ConnectError::Other(error)),
            },
            Ok(Err(TicketError::Auth(message))) => return Err(ConnectError::Auth(message)),
            // No ticket route (older server) or an HTTP failure: try the header path.
            _ => {}
        }
    }

    let mut request = socket_url
        .into_client_request()
        .map_err(|error| ConnectError::Other(error.to_string()))?;
    if !token.is_empty() {
        let value = HeaderValue::from_str(&format!("Bearer {token}"))
            .map_err(|_| ConnectError::Other("The token contains invalid characters".to_owned()))?;
        request.headers_mut().insert("authorization", value);
    }
    match connect_async(request).await {
        Ok((socket, _response)) => Ok(socket),
        Err(WsError::Http(response)) => {
            let status = response.status();
            let body = response
                .body()
                .as_ref()
                .map(|bytes| String::from_utf8_lossy(bytes).trim().to_owned());
            let detail = body
                .filter(|text| !text.is_empty())
                .map(|text| format!("HTTP {status}: {text}"))
                .unwrap_or_else(|| format!("HTTP {status}"));
            if status.is_client_error() {
                Err(ConnectError::Auth(match status.as_u16() {
                    401 => format!("The server rejected this token ({detail})"),
                    403 => format!("This token is not allowed to connect ({detail})"),
                    _ => detail,
                }))
            } else {
                Err(ConnectError::Other(detail))
            }
        }
        Err(error) => Err(ConnectError::Other(error.to_string())),
    }
}
