FROM rust:1.100.1-trixie@sha256:df62ac7989cb1de3fe91497ed50fdb5148534baafcb75bdabef0a5f7b965f7a2 AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY apps/api/Cargo.toml apps/api/build.rs apps/api/
# Compile the dependencies against stub sources first, so this layer stays cached
# until Cargo.toml/Cargo.lock change, not on every source change.
RUN mkdir -p apps/api/src \
    && echo 'fn main() {}' > apps/api/src/main.rs \
    && touch apps/api/src/lib.rs \
    && cargo build --locked --release -p tikkit-api --bin tikkit-api \
    && rm -r apps/api/src
COPY apps/api/migrations/ apps/api/migrations/
COPY apps/api/src/ apps/api/src/
# COPY keeps the context's mtimes; touch so Cargo never mistakes the stubs' output as fresh.
RUN touch apps/api/src/main.rs apps/api/src/lib.rs \
    && cargo build --locked --release -p tikkit-api --bin tikkit-api

FROM debian:trixie-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 tikkit \
    && useradd --uid 10001 --gid 10001 --no-create-home tikkit \
    && install -d -m 0700 -o tikkit -g tikkit /var/lib/tikkit/screenshots
COPY --from=build /src/target/release/tikkit-api /usr/local/bin/tikkit-api
USER 10001:10001
ENTRYPOINT ["/usr/local/bin/tikkit-api"]
