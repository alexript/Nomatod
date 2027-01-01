---
schema: 1
id: SUB-01MB97C8JRP6D0KKF8Y3TFMKE6
kind: subtask
title: Провести native приёмку мыши на всех панелях редактора
priority: 30
parent: TSK-01MB8J7TRMSSW9VJJZHRS53P9G
depends_on:
    - SUB-01MB97C8JRP6D0KKF8Y3GVTB33
result: 'Коммит 2d314e9 Accept pointer controls with a native editor smoke. Добавлены pointer_smoke операционный сценарий и CLI `--pointer-smoke --project <content_copy>`: 37 hover-matched операций на реальном run_game/EditorApp с hover/click/drag/wheel на Overview, Patches, Sequencer, FX, SfxVoices и API Checklist, включая matrix/numeric/note move/duration/velocity, Esc cancel, timeline seek/pan/zoom, resource Open/Edit/Save/Revert/Close. Каждая операция проверяет изменённую модель либо точный Saved/ProjectSame/PatchSame/GraphSame инвариант; ошибки сохраняются в report. Добавлено API wheel row navigation. Прогон на копии crates/nomatod/content под target прошёл 37/37, native_audio=true; callback underrun/rebuffer=0, stream/budget=0, rejected worker commands=0, failure=null. Отчёт target/audio-diagnostics/pointer-smoke/report.json, PNG snapshots в target/audio-diagnostics/pointer-smoke/snapshots/. Пройдены fmt/diff check, editor --scenario-smoke (8 tracks/8 patches, SFX over music, WAV/SVG/PNG), --ui-snapshot, clippy --workspace --all-targets -D warnings и cargo test --workspace -- --test-threads=1 (252 Nomatod + 6 bin, 80 editor, 196 engine, integration/doc tests). AGENTS обновлён командой и отчётом. git status чистый. Все части optional mouse task имеют коммиты d35d1e3, 9e31faf, 72adb10, b02a312, 2d314e9.'
created_at: 2027-01-01T18:14:47.1282053Z
updated_at: 2027-01-01T19:06:37.4771028Z
completed_at: 2027-01-01T19:06:37.4771028Z
reopened_at: null
deleted_at: null
---

Вторая часть SUB-01MB8X5VQRT83H0Y22PFX44MJM после реализации. Добавить/выполнить реальный Windows window smoke с hover/click/drag/wheel на Overview, Patches, Sequencer, FX, SfxVoices и API Checklist/resources, проверяя модель и отсутствие влияния на audio/fixed tick. Прогнать headless scenario/snapshot, fmt, clippy --workspace --all-targets -D warnings, cargo test --workspace. Сохранить отчёт только в target, обновить AGENTS при новых командах, коммит и полный result. Не закрывать при непроверенных панелях.

<!-- tasking-decompose:fingerprint=f40d7f8408c37b2a7230782b8909461749af071fb4a76f7ae8d45b706d537b87:index=1 -->
