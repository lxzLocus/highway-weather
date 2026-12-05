# Rust (std のみ) の極小静的サーバー。index.html / wind-utils.js はバイナリに埋め込み。
# 外部 API (OSRM / Valhalla / Open-Meteo / Nominatim) はすべてブラウザ側から直接叩くため、
# サーバー側の依存・環境変数・キーは一切不要。
FROM rust:1-alpine AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY index.html wind-utils.js ./
RUN cargo build --release --locked

FROM scratch
COPY --from=build /app/target/release/highway-weather /highway-weather
ENV PORT=8080
EXPOSE 8080
USER 65534:65534
HEALTHCHECK --interval=30s --timeout=5s --retries=3 CMD ["/highway-weather", "--health"]
ENTRYPOINT ["/highway-weather"]
