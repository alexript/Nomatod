---
schema: 1
id: SUB-01MBASZBDA88H2GX3437PNCAX8
kind: subtask
title: Применить измеримо выигрышные toolchain/linker/profile меры
priority: 2
parent: TSK-01MBAN2ZJK2TD4ZGRCZ1X96JMJ
depends_on:
    - SUB-01MBASZBDA88H2GX34363V35F7
result: 'Выполнено в коммите eecf64a (build: prune platform features and tune dev profile). Применены per-target wgpu backends (Windows dx12, Linux vulkan+gles, macOS metal; wgsl) и Linux-only winit wayland/x11; nomatod dev opt-level=0, syringa-p остаётся 2, debug assertions/release сохранены. Stabilized before→after (jobs=2): cold 891.58→441.57 s (2.02x); incremental syringa-p 40.21→26.63 s, nomatod 19.20→13.24 s, editor 24.73→15.96 s; check 7.05→5.11 s; clippy 16.86→10.75 s; test 502.65→527.47 s (+4.94%, явный следующий target). Цель 4x пока не достигнута, это задокументировано для зависимых подзадач. Runtime: operator menu 5.24 ms mean, native audio 0 errors, 33 regression scenarios зелёные; after full fmt/clippy/test зелёные. Rust-lld отклонён: 4 задокументированные попытки, stable 1.101 требует unstable options либо generic driver error. syringa-p opt0 и cgu=1 отклонены как более медленные. Сводка target/build-diagnostics/round2-comparison.json; сырые before/after и experiment logs сохранены. AGENTS.md обновлён.'
created_at: 2027-01-02T08:59:01.4188122Z
updated_at: 2027-01-02T11:24:12.210463Z
completed_at: 2027-01-02T11:24:12.210463Z
reopened_at: null
deleted_at: null
---

По результатам диагностики измерить и применить лучшую комбинацию toolchain/linker/dev-profile/feature pruning; stabilized after-замеры тех же сценариев, проверка Windows поведения и аудио, откат мер без выигрыша, коммит.

<!-- tasking-decompose:fingerprint=570716ee1cc7e40cd44b688943c5d67e05247adcd1727813e5f363a6fe782b1f:index=1 -->
