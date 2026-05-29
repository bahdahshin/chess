FROM node:22-bookworm-slim AS frontend

WORKDIR /app

COPY package.json package-lock.json ./
RUN npm ci

COPY tsconfig.json ./
COPY frontend ./frontend
RUN npm run build

FROM rust:1-bookworm AS builder

WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY templates ./templates
COPY migrations ./migrations

RUN cargo build --release --locked

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --create-home --shell /usr/sbin/nologin appuser

WORKDIR /app

COPY --from=builder /app/target/release/bchess /usr/local/bin/bchess
COPY assets ./assets
COPY --from=frontend /app/assets/chess.js ./assets/chess.js
COPY --from=frontend /app/assets/chess.js.map ./assets/chess.js.map

ENV BIND_ADDR=0.0.0.0:3000
ENV RUST_LOG=bchess=info,tower_http=info

USER appuser
EXPOSE 3000

CMD ["bchess"]
