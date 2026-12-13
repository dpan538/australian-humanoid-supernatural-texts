FROM rust:1-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY website ./website
COPY public ./public
COPY app ./app
RUN cargo build --locked --release -j 2 && \
    ./target/release/archive-build && \
    cp -aL website/dist/current /bundle && \
    chmod -R a+rX /bundle

FROM debian:bookworm-slim
WORKDIR /srv
COPY --from=build /src/target/release/archive-web ./archive-web
COPY --from=build /bundle ./current
ENV AUSFIGURES_HOST=0.0.0.0 PORT=3187 AUSFIGURES_DIST=/srv
EXPOSE 3187
USER 65532:65532
ENTRYPOINT ["/srv/archive-web"]
