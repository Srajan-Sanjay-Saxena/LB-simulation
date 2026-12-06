# RsLb

A load balancer written in Rust, built up incrementally. This first version is
a **Layer 4 (TCP) round-robin reverse proxy**: it listens on one address and
forwards each incoming connection to a backend chosen in round-robin order,
splicing bytes in both directions.

Because it works at the TCP level, it is protocol-agnostic. It balances HTTP,
but also anything else that runs over TCP.

## Build & run

```sh
cargo build
cargo run -- config.toml   # config path is optional; defaults to ./config.toml
```

Set log verbosity with `RUST_LOG` (e.g. `RUST_LOG=debug cargo run`).

## Configuration

See [`config.toml`](./config.toml):

```toml
listen = "127.0.0.1:8080"
backends = [
    "127.0.0.1:9001",
    "127.0.0.1:9002",
]
```

## Try it locally

Start a couple of backends in separate terminals, then point a client at RsLb:

```sh
# terminal 1 & 2: trivial backends
python3 -m http.server 9001
python3 -m http.server 9002

# terminal 3: run RsLb
cargo run

# terminal 4: requests get spread across backends
curl http://127.0.0.1:8080/
```

## Connection tracking

Each backend keeps a live `active_connections` count. Selection returns a
`BackendLease` rather than a bare address: creating the lease increments the
chosen backend's count, and dropping it decrements the count. Because `Drop`
runs on every exit path (normal completion, an early `?` return on a failed
upstream connect, or task cancellation), a slot can never leak. This count is
the input a least-connections strategy will read next.

## Project layout

| File            | Responsibility                                                   |
| --------------- | ---------------------------------------------------------------- |
| `src/main.rs`   | Entry point: load config, build pool, run the proxy.             |
| `src/config.rs` | Parse and validate the TOML config.                              |
| `src/backend.rs`| `Backend` (address + connection count) and `Pool`.               |
| `src/backend/lease.rs` | `BackendLease`: RAII `+1` on create, `-1` on drop.        |
| `src/backend/strategy.rs` | `Strategy` trait and `RoundRobin`.                     |
| `src/proxy.rs`  | Accept connections and splice bytes to a backend.                |

## Roadmap

Planned features to layer on top of this base:

- [ ] More strategies: **least-connections** (counts already tracked), weighted round-robin, IP hash
- [ ] Active health checks (drop/restore backends automatically)
- [ ] Layer 7 (HTTP) awareness: path/host routing, headers
- [ ] Connection limits, timeouts, and graceful backend draining
- [ ] Metrics endpoint (requests, active connections, per-backend stats)
- [ ] TLS termination
- [ ] Hot config reload
