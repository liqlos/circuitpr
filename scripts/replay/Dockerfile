FROM rust:1-slim-bookworm
RUN rustup component add llvm-tools-preview && apt-get update && apt-get install -y --no-install-recommends python3 && rm -rf /var/lib/apt/lists/*
