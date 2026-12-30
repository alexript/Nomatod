---
schema: 1
id: SUB-01MB2CAFPDEW4E2CFTXEEG9EMH
kind: subtask
title: Добавить renderer и keyboard/gamepad smoke арсенала
priority: 20
parent: TSK-01MB1M178H2M5JJ08EWS2MGMC0
depends_on:
    - SUB-01MB2CAFPDEW4E2CFTXBSJ6ANR
result: 'Добавлены векторный renderer арсенала arsenal_visual и флаг --arsenal-smoke. UI показывает операторов, артефакты с прокруткой, качество, слоты, описания эффектов, эффективность, совместимость, причины блокировки и итоговые параметры; добавлены английские строки. Smoke на реальных привязках клавиатуры и геймпада экипирует всех шести операторов между уровнями, проверяет low efficiency/incompatible/no effect, запрет смены оператора и экипировки неактивных на уровне, смену оружия активным оператором и тесселляцию 322 сцен. Проверки пройдены: cargo run -p nomatod -- --arsenal-smoke; cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (218 тестов). Коммит 4b1cf5a.'
created_at: 2026-12-30T02:26:30.7333379Z
updated_at: 2026-12-30T07:51:18.1677261Z
completed_at: 2026-12-30T07:51:18.1677261Z
reopened_at: null
deleted_at: null
---

Отрисовать арсенал, качество, эффекты, совместимость, причины блокировки и итоговые параметры векторными панелями/текстом. Добавить --arsenal-smoke: клавиатура и геймпад экипируют всю бригаду между уровнями, в уровне только активного; несовместимые/неэффективные варианты объясняются, operator lock нельзя обойти, сцены тесселлируются.

<!-- tasking-decompose:fingerprint=6d1ca4c36b68a92e4d945a4097fd775194082897a52aa5d95f30242bb123dfa6:index=1 -->
