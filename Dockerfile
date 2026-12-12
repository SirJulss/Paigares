# Paigares home server: keeps the notebooks of all devices and shows them in a browser (read only).
# With PAIGARES_AI=1 it also runs the handwriting models (on the CPU), for devices without them.
#
#   docker compose up -d                       (see compose.yaml)
#   docker exec paigares paigares pair         a code to pair a device or log in a browser

# ------------------------------------------------------------------ the program
FROM rust:1-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY static ./static
RUN cargo build --release --locked -p paigares-server

# ------------------------------------------------------------------ llama.cpp, for PAIGARES_AI=1
FROM ubuntu:24.04 AS llama
ARG LLAMA_CPP_REF=e73bdeb3436c60a96ed02f8649078298ee5deea1
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends ca-certificates git cmake build-essential \
    && rm -rf /var/lib/apt/lists/*
RUN git init -q /llama.cpp && cd /llama.cpp \
    && git remote add origin https://github.com/ggml-org/llama.cpp \
    && git fetch -q --depth 1 origin "$LLAMA_CPP_REF" && git checkout -q FETCH_HEAD
# one build for every x86-64 or ARM CPU: the fastest variant is picked when it starts
RUN cmake -S /llama.cpp -B /llama.cpp/build -DCMAKE_BUILD_TYPE=Release -DLLAMA_CURL=OFF \
      -DGGML_NATIVE=OFF -DGGML_BACKEND_DL=ON -DGGML_CPU_ALL_VARIANTS=ON -DBUILD_SHARED_LIBS=ON \
      -DLLAMA_BUILD_TESTS=OFF -DLLAMA_BUILD_EXAMPLES=OFF \
    && cmake --build /llama.cpp/build --target llama-server -j "$(nproc)" \
    && mkdir -p /opt/llama.cpp/bin \
    && cp /llama.cpp/build/bin/llama-server /opt/llama.cpp/bin/ \
    && cp /llama.cpp/build/bin/*.so* /opt/llama.cpp/bin/

# ------------------------------------------------------------------ the image
FROM ubuntu:24.04
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends ca-certificates libgomp1 \
      texlive-latex-recommended texlive-fonts-recommended texlive-pictures texlive-lang-german \
      texlive-luatex latexmk lmodern \
    && rm -rf /var/lib/apt/lists/* \
    && (userdel --remove ubuntu 2>/dev/null || true) \
    && useradd --create-home --home-dir /data --uid 1000 paigares
COPY --from=build /src/target/release/paigares /usr/local/bin/paigares
COPY --from=build /src/static /usr/local/share/paigares/static
COPY --from=llama /opt/llama.cpp/bin /opt/llama.cpp/bin
COPY deploy/docker-entrypoint.sh /usr/local/bin/paigares-entrypoint
ENV LD_LIBRARY_PATH=/opt/llama.cpp/bin PAIGARES_AI=0
USER paigares
WORKDIR /data
VOLUME /data
EXPOSE 8765
ENTRYPOINT ["/usr/local/bin/paigares-entrypoint"]
