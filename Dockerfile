# Stage 1: Build static React SPA
FROM node:22-bookworm-slim AS frontend-builder

WORKDIR /src/frontend
RUN corepack enable

COPY frontend/package.json frontend/pnpm-lock.yaml frontend/pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile

COPY frontend/ ./
RUN pnpm build

# Stage 2: Build Rust backend and migration CLI
FROM rust:1-bookworm AS backend-builder

WORKDIR /src/backend
COPY backend/Cargo.toml backend/Cargo.lock ./
COPY backend/migrations ./migrations
COPY backend/src ./src

RUN cargo build --release --bins

# Stage 3: Minimal runtime image
FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    && rm -rf /var/lib/apt/lists/*

RUN adduser --disabled-password --gecos "" appuser

WORKDIR /app
COPY --from=backend-builder /src/backend/target/release/rdk-backend /usr/local/bin/rdk-backend
COPY --from=backend-builder /src/backend/target/release/migrate_legacy /usr/local/bin/migrate_legacy
COPY --from=frontend-builder /src/frontend/dist /app/frontend/dist
COPY assets/templates /app/assets/templates

RUN ln -s /app/assets/templates /app/file && chown -R appuser:appuser /app

USER appuser

ENV HOST=0.0.0.0 \
    PORT=8000 \
    STATIC_DIR=/app/frontend/dist \
    TEMPLATE_DIR=/app/assets/templates \
    COOKIE_SECURE=true \
    COOKIE_SAME_SITE=Lax

EXPOSE 8000

CMD ["rdk-backend"]
