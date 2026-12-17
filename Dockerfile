# The image of kaleidata: the static Linux binary and nothing else (ADR-0025).
#
# It copies binaries that were built before, as dist/<arch>/kaleidata:
#   pnpm build
#   cargo build --release --locked -p kaleidata-cli --target <cpu>-unknown-linux-musl
FROM scratch
ARG TARGETARCH
LABEL org.opencontainers.image.title="kaleidata" \
      org.opencontainers.image.source="https://github.com/otajisan/kaleidata" \
      org.opencontainers.image.licenses="MIT OR Apache-2.0"
COPY --chmod=755 dist/${TARGETARCH}/kaleidata /kaleidata
USER 65532:65532
EXPOSE 8080
ENTRYPOINT ["/kaleidata"]
CMD ["serve", "--host", "0.0.0.0"]
