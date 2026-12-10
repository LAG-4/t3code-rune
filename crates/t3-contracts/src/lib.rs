//! Wire types for the T3 Code client protocol.
//!
//! The server speaks Effect RPC over a WebSocket: one JSON-encoded protocol message per frame.
//! Requests carry a caller-chosen id, stream responses arrive as `Chunk` arrays and end in an
//! `Exit`, and every chunk is acknowledged so the server's output window keeps moving.

pub mod command;
pub mod diff;
pub mod rpc;
pub mod search;
pub mod server;
pub mod shell;
pub mod thread;

pub use command::*;
pub use diff::*;
pub use rpc::*;
pub use search::*;
pub use server::*;
pub use shell::*;
pub use thread::*;

/// T3 Code's orchestration protocol version, sent on the socket URL.
pub const ORCHESTRATION_PROTOCOL_VERSION: u32 = 2;
