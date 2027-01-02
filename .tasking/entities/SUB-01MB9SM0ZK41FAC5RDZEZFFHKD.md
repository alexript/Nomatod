---
schema: 1
id: SUB-01MB9SM0ZK41FAC5RDZEZFFHKD
kind: subtask
title: Измерить baseline сборки и найти узкие места
priority: 20
parent: TSK-01MB8WZZQ3AHAKEBF5E1DVFX1P
result: 'Baseline завершён без изменений git. Окружение: aarch64-pc-windows-msvc, rustc/cargo 1.101.0, 8 logical CPU, 8 GB RAM, commit c91a73ae66156fbcffdc13f0aae50af59c73dd2c, CARGO_BUILD_JOBS=2. Сырые данные target/build-diagnostics/before/{environment.txt,cold-build.log,cold-build-timings.html,summary.json,analysis.json} и отдельные logs/HTML для каждой warm команды. Cold 987.458s; incremental syringa-p/nomatod/editor 73.527/71.329/36.818s; check 17.549s; clippy 39.012s; test 569.250s, всё exit 0. Cargo: cold 986.8s, nomatod lib 352.63s (313.52 codegen), syringa-p lib 299.15s (268.14 codegen), nomatod bin 116.61s; editor 47.54s, два engine bins 37.26/36.10s. Вывод: 89-90% codegen у основных libs, измерять line-tables-only и rust-lld с сохранением opt-level; dependency feature removal пока не обосновано.'
created_at: 2027-01-01T23:33:35.8598344Z
updated_at: 2027-01-02T00:06:10.2444733Z
completed_at: 2027-01-02T00:06:10.2444733Z
reopened_at: null
deleted_at: null
---

Первая часть TSK-01MB8WZZQ3AHAKEBF5E1DVFX1P. Без изменения build config зафиксировать hardware/OS/rustc и сырые отчёты target/build-diagnostics/before/: cold workspace build в отдельном fresh target с CARGO_BUILD_JOBS=2, incremental после одной правки каждого из 3 крейтов, cargo check/clippy/test workspace с --timings или эквивалентом. Не удалять основной target и не запускать параллельные сборки. Сохранить wall/user timings и Cargo timings HTML, определить codegen/linker/dependency bottlenecks. Откатить только probe-правки. Результат с путями/числами, коммит не требуется если меняются только target/tasking.
