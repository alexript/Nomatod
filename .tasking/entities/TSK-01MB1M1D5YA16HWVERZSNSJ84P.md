---
schema: 1
id: TSK-01MB1M1D5YA16HWVERZSNSJ84P
kind: task
title: Оформить syringa-p как переиспользуемую библиотеку
priority: 30
parent: STO-01MB1KJXH723ACMP124N7Y2MSB
depends_on:
    - TSK-01MB1KNDJJ4VQDG2DB9YYS3347
    - TSK-01MB1KNETETX7YDGQ4E25PA206
    - TSK-01MB1KRAC7C1Q18NKR7NXJF71P
    - TSK-01MB1KYCXWDGYZ24PZNW5ZCQN9
    - TSK-01MB1M16B70D2P3W7YH2M81D9W
    - TSK-01MB1M1AV9W1FC47803GDS24HN
result: 'Задача декомпозирована и все три подзадачи закрыты. Стабилизирован rustdoc публичных app/window/time/input, wgpu/vector и audio/FM API с 4 исполняемыми doctest. Добавлен standalone `cargo run -p syringa-p --example minimal` (256 FM samples, 3 реальных vector frames). Игровые compiled-партии удалены из библиотеки; граница пакета закреплена автоматическим tests/package_boundaries.rs. Финальные проверки: fmt, clippy -D warnings, rustdoc -D warnings, 310 unit + 4 doc tests, sequencer smoke и 33 regression scenarios. Коммиты: 030f72e (platform docs), 7ec970d (graphics/audio docs), 75cf947 (library example and boundaries).'
created_at: 2026-12-29T19:22:07.4228459Z
updated_at: 2026-12-30T15:34:48.7221928Z
completed_at: 2026-12-30T15:34:36.0828472Z
reopened_at: null
deleted_at: null
---

Стабилизировать публичные API окон/времени/wgpu/векторной графики/ввода/аудио, добавить rustdoc и минимальный пример вне игрового кода Nomatod, убрать зависимости библиотеки от контента игры. Критерий: пример собирается и использует опубликованные в workspace API, границы пакетов проверены, назначение и расширение модулей описаны.
