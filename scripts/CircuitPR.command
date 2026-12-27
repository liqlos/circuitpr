#!/bin/zsh
set -eu
cd "${0:A:h:h}"
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"
if [[ ! -x target/release/circuit ]]; then
    (cd apps/studio && npm ci --no-audit --no-fund && npm run build)
    cargo build -p circuit --release --locked
fi
if [[ -z "${CIRCUIT_Z3:-}" && ! -x .tools/bin/z3 ]] && ! command -v z3 >/dev/null; then
    echo "Z3 не найден. Проверки, требующие решателя, останутся открытыми."
fi
exec ./target/release/circuit -C . ui --demo "$@"
