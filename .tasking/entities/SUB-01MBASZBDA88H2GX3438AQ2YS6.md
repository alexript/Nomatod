---
schema: 1
id: SUB-01MBASZBDA88H2GX3438AQ2YS6
kind: subtask
title: Сократить оставшиеся test/clippy расходы
priority: 2
parent: TSK-01MBAN2ZJK2TD4ZGRCZ1X96JMJ
depends_on:
    - SUB-01MBASZBDA88H2GX3437PNCAX8
result: 'Выполнено в коммите f3903af (build: restore nomatod test optimization). Добавлен [profile.test.package.nomatod] opt-level=1 при dev=0. Stabilized independent test 487.79 s против 502.65 s before и 527.47 s с test=0; все тесты зелёные, финальные fmt/clippy -D warnings зелёные. Консолидация 15 integration targets в 3 была реализована со общим Send-safe allocator/mutex, полностью собрана и все тесты прошли, но stabilized test 1016.83 s (710 s compile) показал регрессию; изменения полностью откачены, исходные binaries восстановлены и повторно прошли. Clippy consolidation не дал полезного выигрыша; sccache отсутствует и не добавлен, rust-cache сохранён. Resource-e2e isolation не менялся. target/build-diagnostics/round2-comparison.json обновлён, включая таблицу отклонённой консолидации и текущий test result. AGENTS.md обновлён.'
created_at: 2027-01-02T08:59:01.4188122Z
updated_at: 2027-01-02T12:36:25.3875296Z
completed_at: 2027-01-02T12:36:25.3875296Z
reopened_at: null
deleted_at: null
---

Сократить оставшиеся test/clippy расходы через консолидацию линковок, устранение дублирования и опциональный cache только при замеренном выигрыше; сохранить обязательные проверки и resource-e2e target isolation, обновить round2 сравнение и закоммитить.

<!-- tasking-decompose:fingerprint=570716ee1cc7e40cd44b688943c5d67e05247adcd1727813e5f363a6fe782b1f:index=2 -->
