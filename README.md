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
cargo run
```

Set log verbosity with `RUST_LOG` (e.g. `RUST_LOG=debug cargo run`).

## Configuration

For now the listen address and backends are constants at the top of
`src/main.rs`.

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

## Project layout

| File            | Responsibility                                                   |
| --------------- | ---------------------------------------------------------------- |
| `src/main.rs`   | Entry point: build the pool, run the proxy.             |
| `src/backend.rs`| `Backend` and `Pool`.                                            |
| `src/backend/strategy.rs` | `Strategy` trait and `RoundRobin`.                     |
| `src/proxy.rs`  | Accept connections and splice bytes to a backend.                |

## Roadmap

Planned features to layer on top of this base:

- [ ] More strategies: least-connections, weighted round-robin, IP hash
- [ ] Active health checks (drop/restore backends automatically)
- [ ] Layer 7 (HTTP) awareness: path/host routing, headers
- [ ] Connection limits, timeouts, and graceful backend draining
- [ ] Metrics endpoint (requests, active connections, per-backend stats)
- [ ] TLS termination
- [ ] Hot config reload
