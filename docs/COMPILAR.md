# Compilar o USIS Projetor

Só para quem vai mexer no código. Para usar o programa, veja [Instalar](../README.md#instalar).

No Ubuntu, instale as dependências:

```bash
sudo apt install build-essential cmake nasm pkg-config libclang-dev nodejs npm rustc cargo \
  libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libssl-dev libpipewire-0.3-dev \
  libxcb1-dev libxcb-shm0-dev libxcb-randr0-dev libxcb-xfixes0-dev libegl-dev libgbm-dev libwayland-dev
```

Em sistemas baseados no Ubuntu 24.04, como o Zorin OS 18, o Rust e o Node.js do apt são antigos: use o [rustup](https://rustup.rs) e o Node.js 22.

Na pasta `frontend`, instale os pacotes e compile:

```bash
npm ci
```

```bash
npm run tauri build -- --no-bundle
```

O programa fica em `frontend/src-tauri/target/release/libremp-app`.
