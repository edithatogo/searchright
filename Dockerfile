# syntax=docker/dockerfile:1.29
FROM rust:1.100.1-slim-bookworm@sha256:47145dcd375f5f2a29b245a79009b5a341c6001cf42e9bff5f5e5ab9f4abf16a AS builder
WORKDIR /src
COPY . .
RUN test -f Cargo.lock && cargo build --locked --release -p searchright-mcp

FROM debian:bookworm-slim@sha256:734a72b3d6142a71993b4bc580ca01d8ca687f77a2c422d96a961d3376b179bc
LABEL org.opencontainers.image.source="https://github.com/edithatogo/searchright" \
      org.opencontainers.image.description="Searchright systematic-search MCP server" \
      io.modelcontextprotocol.server.name="io.github.edithatogo/searchright"
RUN useradd --create-home --uid 10001 searchright
COPY --from=builder /src/target/release/searchright-mcp /usr/local/bin/searchright-mcp
USER searchright
ENTRYPOINT ["/usr/local/bin/searchright-mcp"]
