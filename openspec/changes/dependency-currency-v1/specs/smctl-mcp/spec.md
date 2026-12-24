# Spec Delta

## ADDED Requirements

### Requirement: Handshake compatibility

`smctl-mcp` SHALL accept clients that open a session with the MCP `initialize` handshake, on both the stdio and SSE transports, whether or not it also supports newer protocol revisions. A protocol upgrade MUST NOT change tool names, resource URIs, or the log events emitted for tool calls and resource reads.

#### Scenario: Older client over stdio

- **WHEN** a client sends `initialize` with `protocolVersion` `2024-11-05` over stdio
- **THEN** the server MUST answer with a successful `initialize` result
- **AND** a following `tools/call` MUST be dispatched and logged with `SMCTL-0202`

#### Scenario: Client over SSE

- **WHEN** a client completes the `initialize` handshake against the `/mcp` endpoint
- **THEN** the client MUST be able to list tools and call one in the same session

#### Scenario: Catalog is unchanged by an upgrade

- **WHEN** a client lists tools and resources before and after a protocol library upgrade
- **THEN** both lists MUST contain the same tool names and resource URIs
