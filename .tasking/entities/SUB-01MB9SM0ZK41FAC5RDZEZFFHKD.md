---
schema: 1
id: SUB-01MB9SM0ZK41FAC5RDZEZFFHKD
kind: subtask
title: Измерить baseline сборки и найти узкие места
priority: 20
parent: TSK-01MB8WZZQ3AHAKEBF5E1DVFX1P
created_at: 2027-01-01T23:33:35.8598344Z
updated_at: 2027-01-01T23:33:35.8598344Z
completed_at: null
reopened_at: null
deleted_at: null
---

Первая часть TSK-01MB8WZZQ3AHAKEBF5E1DVFX1P. Без изменения build config зафиксировать hardware/OS/rustc и сырые отчёты target/build-diagnostics/before/: cold workspace build в отдельном fresh target с CARGO_BUILD_JOBS=2, incremental после одной правки каждого из 3 крейтов, cargo check/clippy/test workspace с --timings или эквивалентом. Не удалять основной target и не запускать параллельные сборки. Сохранить wall/user timings и Cargo timings HTML, определить codegen/linker/dependency bottlenecks. Откатить только probe-правки. Результат с путями/числами, коммит не требуется если меняются только target/tasking.
