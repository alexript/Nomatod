---
schema: 1
id: SUB-01MB9BFF0Q4N98DBHZG14A6RA4
kind: subtask
title: Создать схему Neurocast, compiler контуров и валидатор
priority: 30
parent: TSK-01MB8N22B5WPD35KKV4DBCXJEF
result: 'Выполнено коммитом 6c131a3. Добавлен graphics::neurocast::NeurocastResource: строгая schema_version=1 JSON-модель, metrics/stroke defaults, glyph/mark IDs и Unicode validation, polyline/quadratic/cubic, closed/join/cap, advance/stroke overrides, composition с top/center/below anchors, mirror_x_of и scale variants, deterministic fallback. Добавлены resolve_id/resolve_char и compile в существующие VectorPath через VectorPath::transformed; Roboto не изменён. Встроенный assets/fonts/neurocast-smoke.json покрывает space/NBSP, composed mark, mirror pair, curves, scale и fallback. Проверки: cargo fmt --all -- --check; CARGO_BUILD_JOBS=2 cargo clippy -p syringa-p --all-targets -- -D warnings; CARGO_BUILD_JOBS=2 cargo test -p syringa-p -- --test-threads=1 — 200 unit, все integration/GPU и 4 doc tests зелёные.'
created_at: 2027-01-01T19:26:26.3270504Z
updated_at: 2027-01-01T19:45:40.932334Z
completed_at: 2027-01-01T19:45:40.932334Z
reopened_at: null
deleted_at: null
---

Первая часть TSK-01MB8N22B5WPD35KKV4DBCXJEF. Добавить crates/syringa-p/assets/fonts/ и Rust model для schema_version/id/global metrics/stroke defaults/marks/glyphs; polyline/quadratic/cubic, closed/join/cap, advance/stroke override, composition+anchors, mirror_x_of/scale variants, deterministic fallback. Реализовать resolve/compile в существующие engine vector paths без bitmap/TTF dependency и без изменения Roboto. Модульные тесты: schema/IDs/codes, finite/ranges, composition links, positive advances кроме marks, empty space/NBSP, fallback, mirror и no duplicate hand-authored mirror. Добавить малый встроенный smoke resource для тестов. fmt/clippy syringa-p, коммит.

<!-- tasking-decompose:fingerprint=ad6de349b582a575a20fc8f5c7047c98e9e62d65962a65c3b4c165d8d2b8201b:index=0 -->
