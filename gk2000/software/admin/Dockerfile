# gamekid-admin. Build context: the Rust workspace (gk2000/software), for ../core:
#   docker build -f admin/Dockerfile -t gamekid-admin:0.4.0 .
FROM rust:1-bookworm AS build
WORKDIR /src
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p gamekid-admin \
    && cp target/release/gamekid-admin /usr/local/bin/

FROM debian:bookworm-slim
COPY --from=build /usr/local/bin/gamekid-admin /usr/local/bin/
# TrueNAS apps user; the data directory must be writable by it.
USER 568:568
ENV GAMEKID_DATA_DIR=/data GAMEKID_LISTEN=0.0.0.0:8000
VOLUME /data
EXPOSE 8000
HEALTHCHECK --interval=30s --timeout=5s CMD ["gamekid-admin", "healthcheck"]
ENTRYPOINT ["gamekid-admin"]
CMD ["serve"]
