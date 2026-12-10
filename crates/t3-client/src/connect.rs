//! Establishing the WebSocket, including the bearer handshake.

use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Error as WsError;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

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

/// Opens the socket. Bearer credentials travel in a header, which browser WebSockets cannot do
/// but a native client can.
pub async fn connect(url: &str, token: &str) -> Result<Ws, ConnectError> {
    let mut request = url
        .into_client_request()
        .map_err(|error| ConnectError::Other(error.to_string()))?;
    let token = token.trim();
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
