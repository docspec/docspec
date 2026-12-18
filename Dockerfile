# syntax=docker/dockerfile:1

# ─ Builder ─
FROM rust:1-alpine3.24 AS builder

RUN apk add --no-cache musl-dev

WORKDIR /build

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY bindings ./bindings

RUN cargo build -p docspec-cli --release && \
  mkdir -p /out && \
  cp target/release/docspec /out/docspec

# ─ Runtime ─
FROM alpine:3.24

# The builder's host target is <arch>-unknown-linux-musl, which links
# static-pie by default, so the binary needs no loader or shared libraries.
# Alpine stays as the base because the HEALTHCHECK uses busybox `wget`.
RUN addgroup -S -g 10001 docspec \
  && adduser -S -D -u 10001 -G docspec docspec

COPY --from=builder /out/docspec /usr/local/bin/docspec

USER 10001:10001

EXPOSE 3000

STOPSIGNAL SIGTERM

HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
  CMD wget --no-verbose --tries=1 --spider http://127.0.0.1:3000/health || exit 1

ARG IMAGE_VERSION=unknown
ARG IMAGE_REVISION=unknown

LABEL org.opencontainers.image.title="docspec" \
  org.opencontainers.image.description="DocSpec HTTP document conversion server" \
  org.opencontainers.image.source="https://github.com/docspec/docspec" \
  org.opencontainers.image.version="${IMAGE_VERSION}" \
  org.opencontainers.image.revision="${IMAGE_REVISION}" \
  org.opencontainers.image.licenses="MIT"

ENTRYPOINT ["/usr/local/bin/docspec", "http"]
CMD ["--host", "0.0.0.0", "--port", "3000"]
