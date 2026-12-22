//! Pre-`initialize` message handling for the stdio transport (GH #615,
//! REQ-TRS-MCP-051).
//!
//! rmcp's server handshake answers a `ping` that precedes `initialize` but ends
//! the session on any other message. Some clients open with a probe of their
//! own — GitHub Copilot CLI sends `server/discover` first — and then fall back
//! to `initialize` once the server says it does not know the method. The MCP
//! lifecycle (2025-06-18) says a client SHOULD NOT send anything but pings
//! before `initialize` has been answered, but prescribes no server reaction, so
//! we answer the way JSON-RPC 2.0 does for any method the server does not
//! serve: error -32601. Until `initialize` arrives, [`PreInitGate`]:
//!
//! - answers every request other than `initialize` and `ping` with -32601 and
//!   keeps waiting (rmcp itself answers the pre-init `ping`);
//! - drops notifications, responses and errors (nothing to reply to);
//! - passes `initialize` through, after which it is a plain pass-through.
//!
//! After the handshake an unknown method reaches `on_custom_request`, whose
//! default already answers -32601.

use rmcp::model::{
    ClientJsonRpcMessage, ClientRequest, ErrorCode, ErrorData, ServerJsonRpcMessage,
};
use rmcp::service::{RxJsonRpcMessage, TxJsonRpcMessage};
use rmcp::transport::Transport;
use rmcp::RoleServer;

/// Wraps a server transport and filters what the client sends before
/// `initialize`. See the module docs.
pub struct PreInitGate<T> {
    inner: T,
    initialized: bool,
}

impl<T> PreInitGate<T> {
    pub fn new(inner: T) -> Self {
        PreInitGate { inner, initialized: false }
    }
}

/// The -32601 reply to a request received before `initialize`.
fn method_not_found(method: &str) -> ErrorData {
    ErrorData::new(
        ErrorCode::METHOD_NOT_FOUND,
        format!("method not found: {method} (the server is not initialized; send `initialize` first)"),
        None,
    )
}

impl<T> Transport<RoleServer> for PreInitGate<T>
where
    T: Transport<RoleServer>,
{
    type Error = T::Error;

    fn send(
        &mut self,
        item: TxJsonRpcMessage<RoleServer>,
    ) -> impl std::future::Future<Output = Result<(), Self::Error>> + Send + 'static {
        self.inner.send(item)
    }

    async fn receive(&mut self) -> Option<RxJsonRpcMessage<RoleServer>> {
        loop {
            let msg = self.inner.receive().await?;
            if self.initialized {
                return Some(msg);
            }
            match msg {
                ClientJsonRpcMessage::Request(req) => match &req.request {
                    ClientRequest::InitializeRequest(_) => {
                        self.initialized = true;
                        return Some(ClientJsonRpcMessage::Request(req));
                    }
                    ClientRequest::PingRequest(_) => {
                        return Some(ClientJsonRpcMessage::Request(req));
                    }
                    other => {
                        let reply = ServerJsonRpcMessage::error(
                            method_not_found(other.method()),
                            Some(req.id.clone()),
                        );
                        if let Err(e) = self.inner.send(reply).await {
                            eprintln!("syscribe mcp: could not answer a request sent before initialize: {e}");
                            return None;
                        }
                    }
                },
                // Notifications, responses and errors before `initialize`
                // have no one to answer: drop them and keep waiting.
                _ => {}
            }
        }
    }

    fn close(&mut self) -> impl std::future::Future<Output = Result<(), Self::Error>> + Send {
        self.inner.close()
    }
}
