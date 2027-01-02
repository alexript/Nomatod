---
schema: 1
id: SUB-01MBASZBDA88H2GX34363V35F7
kind: subtask
title: Выполнить round2-before диагностику сборки
priority: 2
parent: TSK-01MBAN2ZJK2TD4ZGRCZ1X96JMJ
result: 'Round2-before диагностика завершена без изменения production/config кода. Все сырые логи, Cargo HTML timings, analysis.json, summary.json и diagnostic-summary.json сохранены в target/build-diagnostics/round2-before/; mm_profdata и time-passes для syringa-p/nomatod в подкаталогах. Stabilized baseline (jobs=2, isolated target): cold 891.58 s; incremental syringa-p 40.21 s, nomatod 19.20 s, editor 24.73 s; check 7.05 s; clippy 16.86 s; test 502.65 s, все тесты зелёные. Cold 187 units: frontend 670.36 s, codegen 762.35 s, unsectioned/final binaries 260.22 s. Nomatod lib 295.55 s (252.84 codegen), syringa-p 252.28 s (218.86 codegen). Rustc: syringa-p total 100.97 s, ThinLTO 39.10, RSS peak 644 MB; nomatod total 162.21 s, ThinLTO 80.23, RSS 627 MB. Test 36 units, 236.55 s unsectioned/final work; 15 integration test files + 3 examples. Приоритеты следующей задачи: bundled rust-lld (-C linker-features=+lld), per-target wgpu/winit features, opt-level/codegen-units/ThinLTO с runtime/audio проверками, консолидация test/example links. Rustup подтверждает 1.101.0 актуальна; rust-lld уже в toolchain. Дубли windows 0.54/0.58 обязаны cpal/gilrs/wgpu и не устраняются простой feature unification. Git working tree чист; фиксация результата выполняется tasking commit.'
created_at: 2027-01-02T08:59:01.4188122Z
updated_at: 2027-01-02T10:00:26.557242Z
completed_at: 2027-01-02T10:00:26.557242Z
reopened_at: null
deleted_at: null
---

Выполнить round2-before диагностику без применения оптимизаций: stabilized baseline по одной методике, cargo --timings для build/test/clippy, rustc self-profile дорогих крейтов, доли frontend/codegen/link, feature unification и стоимость тестовых линковок; сырые отчёты в target/build-diagnostics/round2-before/, список мер с ожидаемым вкладом в result.

<!-- tasking-decompose:fingerprint=570716ee1cc7e40cd44b688943c5d67e05247adcd1727813e5f363a6fe782b1f:index=0 -->
