FROM node:24-bookworm-slim AS frontend
WORKDIR /build/frontend
COPY frontend/package.json frontend/package-lock.json frontend/.npmrc ./
RUN --mount=type=cache,id=lightweight-wol-webui-npm,target=/root/.npm \
    npm ci --include=dev
COPY frontend/svelte.config.js frontend/tsconfig.json frontend/vite.config.ts ./
COPY frontend/src/ ./src/
COPY frontend/static/ ./static/
RUN VITE_REQUEST_URL=none WOL_FRONTEND_OUTPUT_DIR=/out/static npm run build

FROM rust:1-bookworm AS server
ARG TARGETARCH
WORKDIR /build
COPY Cargo.toml Cargo.lock build.rs ./
RUN --mount=type=cache,id=lightweight-wol-webui-cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    cargo fetch --locked
COPY src/ ./src/
RUN --mount=type=cache,id=lightweight-wol-webui-cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=lightweight-wol-webui-cargo-target-${TARGETARCH},target=/build/target,sharing=locked \
    cargo build --locked --release --bin lightweight-wol-webui \
    && install -Dm755 target/release/lightweight-wol-webui /out/lightweight-wol-webui

FROM debian:12-slim
WORKDIR /app
COPY --from=frontend /out/static/ ./static/
COPY --from=server /out/lightweight-wol-webui ./lightweight-wol-webui
RUN install -d -m 750 -o 10001 -g 10001 /app/data
USER 10001:10001
EXPOSE 25533
ENTRYPOINT ["/app/lightweight-wol-webui"]
