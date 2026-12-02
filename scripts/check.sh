#!/bin/bash
# Полная проверка Кладовки: Rust-тесты, фронт-тесты и tsc.
# Падает, если хоть что-то не прошло. Используется и руками, и как `-- <check>`
# для shrink-anything.
#
# Блокировка обязательна: параллельные прогоны делят target/ и мешают друг другу
# (cargo перелинковывает бинарь, пока другой прогон его исполняет), а тесты с
# tauri::test::mock_app() не переносят конкуренции.
#
# На macOS нет `flock` (это GNU-утилита), поэтому блокировка через атомарный mkdir.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1

LOCKDIR=/tmp/kladovka-check.lock.d
ACQUIRED=0
for _ in $(seq 1 600); do
    # Атомарная попытка: mkdir создаёт PID-файл сразу вместе с каталогом,
    # поэтому «лока без pid» не существует и подбирать его по отсутствию pid нельзя.
    if mkdir "$LOCKDIR" 2>/dev/null; then
        ACQUIRED=1
        break
    fi
    # Подобрать лок, оставшийся от убитого прогона: только по живому PID владельца.
    if [ -d "$LOCKDIR" ]; then
        OWNER=$(cat "$LOCKDIR/pid" 2>/dev/null || echo "")
        if [ -n "$OWNER" ] && ! kill -0 "$OWNER" 2>/dev/null; then
            rm -rf "$LOCKDIR"
            continue
        fi
    fi
    sleep 1
done
if [ "$ACQUIRED" -ne 1 ]; then
    echo "LOCK_TIMEOUT: $LOCKDIR занят дольше 10 минут"
    exit 1
fi
echo $$ > "$LOCKDIR/pid"
trap 'rm -rf "$LOCKDIR"' EXIT INT TERM

cargo test --quiet --lib --tests --manifest-path src-tauri/Cargo.toml > /tmp/kladovka-cargo.log 2>&1
RC=$?
if [ $RC -ne 0 ]; then
    echo "CARGO_FAILED rc=$RC"
    grep -E 'FAILED|panicked|^error' /tmp/kladovka-cargo.log | head -5
    exit 1
fi

FAILS=$(grep -cE 'test result: FAILED|panicked at' /tmp/kladovka-cargo.log)
if [ "$FAILS" != "0" ]; then
    echo "FAILS=$FAILS"
    exit 1
fi

TOTAL=$(grep -E '^test result: ok\.' /tmp/kladovka-cargo.log | awk '{s+=$4} END {print s+0}')
if [ "$TOTAL" -lt 100 ]; then
    echo "TOO_FEW_TESTS total=$TOTAL"
    exit 1
fi

pnpm test --silent > /tmp/kladovka-pnpm.log 2>&1
RC=$?
if [ $RC -ne 0 ]; then
    echo "PNPM_FAILED"
    tail -10 /tmp/kladovka-pnpm.log
    exit 1
fi

# Формат node --test менялся: `# pass 38` и `ℹ pass 38`. Поддержаны оба.
FE=$(grep -E 'pass [0-9]+$' /tmp/kladovka-pnpm.log | tail -1 | grep -oE '[0-9]+$')
if [ -z "$FE" ]; then
    FE=$(grep -E '^# pass' /tmp/kladovka-pnpm.log | awk '{print $3}')
fi
if [ -z "$FE" ] || [ "$FE" -lt 30 ]; then
    echo "TOO_FEW_FE fe='$FE'"
    exit 1
fi

FEFAIL=$(grep -E 'fail [0-9]+$' /tmp/kladovka-pnpm.log | tail -1 | grep -oE '[0-9]+$')
if [ -n "$FEFAIL" ] && [ "$FEFAIL" != "0" ]; then
    echo "FE_FAILS=$FEFAIL"
    exit 1
fi

pnpm exec tsc --noEmit > /tmp/kladovka-tsc.log 2>&1
if [ $? -ne 0 ]; then
    echo "TSC_FAILED"
    head -5 /tmp/kladovka-tsc.log
    exit 1
fi

# unslop-детектор: гейт по noticeable. minor (tracked-caps-label) намеренно
# не валит сборку — это стиль интерфейса, а не дефект.
if [ -f "$HOME/tools/unslop/detect.js" ]; then
    node "$HOME/tools/unslop/detect.js" src --fail-on noticeable > /tmp/kladovka-unslop.log 2>&1
    if [ $? -ne 0 ]; then
        echo "UNSLOP_FAILED (noticeable or above)"
        head -8 /tmp/kladovka-unslop.log
        exit 1
    fi
fi

echo "rust=$TOTAL frontend=$FE tsc=ok a11y=ok"
exit 0
