---
schema: 1
id: SUB-01MB28CV2TDPBV0QFY01YR74NP
kind: subtask
title: Добавить валидацию бюджета и artifact catalog smoke
priority: 20
parent: TSK-01MB1KV61WV2Q2XJZF7D5A0TZC
depends_on:
    - SUB-01MB28CV2TDPBV0QFY01WJSS1W
result: 'Добавлены name/description для всех 24 артефактов и связанных оружий в `crates/nomatod/content/locales/en.json`. Создан `crates/nomatod/src/artifact_catalog_smoke.rs` и флаг `--artifact-catalog-smoke`: реально загружается встроенный JSON, проверяются 12 оружий, 24 артефакта, пять уровней наград, минимум три варианта на оператора, строго растущий бюджет `[6.0, 10.4, 15.2, 20.4, 28.8]`, локализация, отсутствие поздних альтернатив на первом уровне и экипировка альтернативного оружия каждого из шести операторов через `ArtifactRegistry`/`Loadout`. Smoke и стандартные проверки пройдены: fmt, Clippy с `-D warnings`, 203 теста. Коммит: `2300cbd test: add artifact catalog smoke validation`.'
created_at: 2026-12-30T01:17:53.6269772Z
updated_at: 2026-12-30T01:25:32.69555Z
completed_at: 2026-12-30T01:25:32.69555Z
reopened_at: null
deleted_at: null
---

Проверять ссылки, уникальные ID, награды 1–5, совместимость и варианты сборок; рассчитать power budget текущего+предыдущих уровней. Добавить локализацию и --artifact-catalog-smoke с реальной загрузкой JSON, экипировкой альтернатив и бюджетом сложности.

<!-- tasking-decompose:fingerprint=b762884d9979919c4d5f8394353a344a03dad0b6a7afc2f98623b1c985583a6b:index=1 -->
