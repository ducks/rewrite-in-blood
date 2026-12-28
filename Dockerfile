FROM rust:1.100-slim-bookworm AS build
WORKDIR /cli
COPY . .
RUN cargo build --release --locked && target/release/rewrite-in-blood validate
FROM debian:stable-slim
COPY --from=build /cli/target/release/rewrite-in-blood /usr/local/bin/
USER 65532:65532
WORKDIR /tmp
ENTRYPOINT ["rewrite-in-blood"]
CMD ["tree"]
