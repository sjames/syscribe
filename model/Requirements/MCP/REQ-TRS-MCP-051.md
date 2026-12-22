---
type: Requirement
id: REQ-TRS-MCP-051
name: "The MCP server answers a request sent before initialize with method-not-found and keeps waiting for initialize"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-MCP-000]
breakdownAdr: Decisions::MCPServerADR
tags:
  - mcp
  - lifecycle
---

Until it has received `initialize`, `syscribe mcp` shall answer every JSON-RPC request other
than `initialize` and `ping` with error code `-32601` (method not found), shall discard every
notification, response and error message, and shall keep reading stdin for `initialize`; it
shall then complete the handshake and serve the session as if no earlier message had been
sent.

## Behaviour

- **Before `initialize`.** A request such as `server/discover` (sent first by GitHub Copilot
  CLI) or `tools/list` receives a JSON-RPC error with `code: -32601` and the request's `id`;
  the process stays running. A `ping` receives an empty result, as the MCP lifecycle permits.
  Notifications (for example `notifications/cancelled`) receive no reply.
- **After `initialize`.** A request for a method the server does not implement receives a
  `-32601` error and the server continues to answer later requests.
- **End of input.** If stdin closes before `initialize` arrives, the process exits with code
  `0`, as it does when stdin closes during a session (REQ-TRS-MCP-001).

## Rationale

The MCP lifecycle (2025-06-18) says a client SHOULD NOT send requests other than pings before
the server has answered `initialize`, but it does not say how a server reacts when one does.
JSON-RPC 2.0 defines `-32601` for a method the server does not serve, and clients that probe
first (Copilot CLI) fall back to `initialize` on that reply. Ending the process instead made
Syscribe unusable from those clients (GH #615).
