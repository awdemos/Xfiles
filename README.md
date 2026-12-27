# Xfiles

<!-- product-intro-video -->
<a href="https://github.com/awdemos/Xfiles/releases/download/intro-video/awdemos-Xfiles-intro.mp4?v=3"><img src="https://github.com/awdemos/Xfiles/releases/download/intro-video/awdemos-Xfiles-preview.gif?v=3" alt="Xfiles intro video preview (click for full video with sound)" width="100%"></a>

<p align="center"><a href="https://github.com/awdemos/Xfiles/releases/download/intro-video/awdemos-Xfiles-intro.mp4?v=3">Watch or download the intro video with sound (MP4)</a> | <a href="https://github.com/awdemos/Xfiles/releases/download/intro-video/awdemos-Xfiles-poster.jpg?v=3">Poster image</a></p>
<!-- /product-intro-video -->


Xfiles is a single Rust crate (name `xfiles`, version 0.1.0, MIT) that runs an async hub daemon between your agents and your AI backends. It exposes agents, AI endpoints, and hub state as paths in a virtual filesystem, in the style of Plan 9, and routes messages by content rather than by hardcoded addresses.

## What it does

The hub sits in the middle. Agents connect over HTTP or WebSocket and read and write paths instead of calling service-specific SDKs. AI backends (a local model server, a remote API, anything speaking an OpenAI-compatible interface) are registered as endpoints. The hub decides where a message goes, based on what the message says it is.

Two ideas from [Plan 9](https://en.wikipedia.org/wiki/Plan_9_from_Bell_Labs) drive the design: everything is a file, and a central process routes data between applications based on content.

| Plan 9 concept | How Xfiles implements it | Why it matters for agents |
|----------------|--------------------------|---------------------------|
| Everything is a file | The virtual filesystem (VFS) registry in `src/fs` exposes agents, AI endpoints, and hub state as paths (`/net/{id}/ctl`, `/ai/ollama`, `/proc/log`). Agents read and write those paths over HTTP. | One consistent interface for every resource, so agents do not need a client per service. |
| Namespaces | Each agent gets an isolated view of the hub: its own control path, inbox, and capability list under a per-agent prefix. | Agents work in their own context but stay addressable by others. Isolation comes from naming. |
| Plumber | `src/plumber.rs` routes messages by inspecting content type, headers, and regex patterns instead of fixed URLs. A message tagged `type:llm_request` flows to an AI endpoint; `type:mcp_tool_call` goes to a tool provider. | Agents publish messages; the hub decides delivery from intent. |
| Unified addressing | Agents and services share one namespace, so an agent at `/net/alpha` can address `/net/beta` or `/ai/ollama` with the same path syntax. | Location transparency, whether the target is local or remote. |

## A note on "quantum"

The router in `src/quantum` uses quantum vocabulary (amplitudes, entanglement, exploration weighting) as a metaphor for probabilistic bookkeeping. It is randomized selection over weighted state, built on the `rand` and `rand_distr` crates. No quantum hardware, simulators, or quantum libraries are involved.

## Features

- Plan 9 style VFS registry: per-agent namespaces, control paths, inbox paths (`src/fs`)
- Probabilistic endpoint selection with amplitude tracking and exploration/exploitation weighting (`src/quantum`)
- OpenAI-compatible chat proxy with streaming, model aliasing, and forwarding (`src/proxy.rs`)
- Auto-discovery of AI services by port probing and Docker labels (`src/ai/discovery.rs`, `src/ai/probe.rs`, `src/docker.rs`)
- Content-based plumber routing rules (`src/plumber.rs`)
- Per-endpoint circuit breaker with automatic recovery (`src/circuit.rs`)
- Message queue with retry and time-to-live (TTL) pruning (`src/queue.rs`)
- Model Context Protocol (MCP) tool registry and routing (`src/mcp.rs`)
- Bearer token auth and token-bucket rate limiting (`src/auth.rs`, `src/ratelimit.rs`)
- OpenTelemetry tracing with OTLP (OpenTelemetry Protocol) export (`src/telemetry.rs`)
- Optional TLS and mutual TLS (mTLS) via rustls (`src/tls.rs`)
- SQLite persistence for messages, router state, feedback, and delivery tracking (`src/store.rs`, `migrations/`)
- gRPC-style msgpack RPC entry point (`src/grpc.rs`)

## Prerequisites

- A Rust toolchain that supports Cargo edition 2021.
- SQLite for storage. The crate uses the bundled `sqlx` SQLite driver, so no separate database server is required.
- Docker, only if you want label-based endpoint discovery or the container paths in `Dockerfile` and `docker-compose.yml`.

## Quick start

Build:

```bash
cargo build --release
```

Copy the example config and edit it:

```bash
cp xfiles.toml.example xfiles.toml
```

`xfiles.toml.example` is the reference for the config keys.

Run the daemon:

```bash
XFILES_API_KEY=secret cargo run -- serve
```

Then check it from the CLI:

```bash
xfiles health
xfiles agents --api-key secret
xfiles endpoints --api-key secret
```

The subcommands and flags are defined in `src/main.rs`; `--help` is the accurate list.

Run the test suite (13 integration test files under `tests/`):

```bash
cargo test
```

## Architecture

```
┌─────────────┐     WS/HTTP      ┌─────────────────────────────────────┐
│   Agent     │ ◄──────────────► │  Xfiles Hub                         │
│  (any lang) │                  │  ├── VFS Registry (/net, /ai, /proc)│
└─────────────┘                  │  ├── Agent Registry                 │
                                 │  ├── Plumber (content routing)      │
┌─────────────┐     HTTP         │  ├── Quantum Router (probabilistic) │
│  AI Proxy   │ ◄──────────────► │  ├── MCP Registry (tools)           │
│  /v1/chat/  │                  │  ├── Circuit Breaker                │
└─────────────┘                  │  ├── Message Queue                  │
                                 │  └── Store (SQLite)                 │
┌─────────────┐     HTTP         └─────────────────────────────────────┘
│  Ollama/    │ ◄─────────────────────►  Health Probes / Discovery
│  vLLM/etc   │
└─────────────┘
```

## Configuration

Configuration is read from a TOML file and from the environment. See `xfiles.toml.example` for the full set of options and `src/config.rs` for how values are resolved. Key sections:

```toml
[hub]
bind_addr = "0.0.0.0:9999"
database_url = "sqlite:xfiles.db"

[auth]
api_key = "your-secret-key"

[rate_limit]
max_requests = 100
window_secs = 60

[circuit]
failure_threshold = 5
recovery_timeout_secs = 30

[tls]
enabled = false
cert_path = "/etc/xfiles/server.crt"
key_path = "/etc/xfiles/server.key"
client_ca_path = "/etc/xfiles/ca.crt"  # optional, for mTLS

[[ai.endpoints]]
name = "ollama"
url = "http://localhost:11434"
endpoint_type = "inference"
```

## Environment variables

| Variable | Description |
|----------|-------------|
| `XFILES_CONFIG` | Path to TOML config (default: `xfiles.toml`) |
| `XFILES_API_KEY` | Bearer token for admin/proxy endpoints |
| `XFILES_AGENT_TOKEN` | Bearer token for WebSocket connections |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | OpenTelemetry collector endpoint (e.g. `http://localhost:4317`) |

## HTTP API

`openapi.yaml` is the authoritative description of the HTTP routes. The main ones:

| Method | Path | Description |
|--------|------|-------------|
| GET | `/health` | Health check |
| GET | `/metrics` | Prometheus metrics |
| GET | `/agents` | List connected agents |
| GET | `/endpoints` | List AI endpoints with health |
| GET | `/mcp/tools` | List discovered MCP tools |
| GET | `/fs/*path` | Read VFS file or directory |
| POST | `/fs/*path` | Write VFS file |
| POST | `/msg` | Send a message |
| POST | `/v1/chat/completions` | OpenAI-compatible chat proxy |
| GET | `/v1/models` | OpenAI-compatible models list |
| GET | `/quantum/state` | Quantum diagnostics |
| POST | `/quantum/feedback` | Submit routing feedback |
| GET | `/circuit/state` | Circuit breaker diagnostics |
| GET | `/conversations` | List conversations |
| GET | `/conversations/:id/messages` | Messages in a conversation |
| POST | `/grpc` | gRPC-style msgpack RPC |

## WebSocket protocol

Agents connect to `/ws/{agent_id}` and speak JSON:

```json
{"op": "hello", "manifest": {"agent_id": "my-bot", "hostname": "box1", "capabilities": []}}
{"op": "heartbeat"}
{"op": "message", "id": "...", "conversation_id": "...", "path": "/ai", "type": "llm_request", "data": {"prompt": "hi"}}
{"op": "ack", "message_id": "..."}
```

`examples/ws_client.rs` is a runnable reference client. The message shapes are defined in `src/net/protocol.rs`.

## Docker discovery

Label containers to auto-register them as endpoints:

```yaml
labels:
  ai.xfiles.service: "ollama"
  ai.xfiles.type: "inference"
  ai.xfiles.port: "11434"
```

`Dockerfile` and `docker-compose.yml` build and run the hub as a container. `migrations/` holds the SQL schema (`001_init.sql`, `002_delivery_tracking.sql`, `003_events.sql`) and is applied through the `migrate` feature of `sqlx`.

`integrations/` contains a sample multi-service platform setup: its own compose file, per-service config files, a check script, and its own README. Start with [integrations/README.md](integrations/README.md).

## Repository layout

```
src/            hub daemon, VFS, routing, proxy, discovery, telemetry
src/quantum/    probabilistic router state and selection
src/fs/         virtual filesystem registry and vnodes
src/net/        transport and wire protocol
tests/          integration tests
examples/       ws_client reference WebSocket client
migrations/     SQL schema
integrations/   sample platform deployment
openapi.yaml    HTTP API description
xfiles.toml.example   example configuration
```

## License

MIT
