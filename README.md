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

## Project layout

| File            | Responsibility                                        |
| --------------- | ----------------------------------------------------- |
| `src/main.rs`   | Entry point: load config, build pool, run the proxy.  |
| `src/config.rs` | Parse and validate the TOML config.                   |
| `src/backend.rs`| Backend pool and the `Strategy` selection trait.      |
| `src/proxy.rs`  | Accept connections and splice bytes to a backend.     |

## Roadmap

Planned features to layer on top of this base:

- [ ] Active health checks (drop/restore backends automatically)
- [ ] More strategies: weighted round-robin, least-connections, IP hash
- [ ] Layer 7 (HTTP) awareness: path/host routing, headers
- [ ] Connection limits, timeouts, and graceful backend draining
- [ ] Metrics endpoint (requests, active connections, per-backend stats)
- [ ] TLS termination
- [ ] Hot config reload
