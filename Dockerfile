# dufs-cn 镜像：多阶段构建，前端资源在编译期内嵌进二进制
FROM rust:1.100-alpine AS builder
WORKDIR /build
RUN apk add --no-cache musl-dev
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY assets ./assets
RUN cargo build --release --locked

FROM alpine:3.20
RUN apk add --no-cache ca-certificates tzdata \
    && adduser -D -H dufs
COPY --from=builder /build/target/release/dufs /usr/local/bin/dufs
VOLUME ["/data"]
EXPOSE 5000
ENTRYPOINT ["dufs"]
CMD ["/data", "-b", "0.0.0.0", "-p", "5000"]
