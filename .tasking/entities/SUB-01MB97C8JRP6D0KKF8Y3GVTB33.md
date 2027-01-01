---
schema: 1
id: SUB-01MB97C8JRP6D0KKF8Y3GVTB33
kind: subtask
title: Подключить mouse controls Patches, SfxVoices, FX и Overview
priority: 30
parent: TSK-01MB8J7TRMSSW9VJJZHRS53P9G
result: 'Коммит b02a312 Connect pointer controls across the audio editor. Добавлены PointerTarget::ParameterRow/PatchMatrixCell/OverviewTimeline. Patches: numeric row click/drag через существующие clamped EditorAction, operator/scope/library load/save/live audition controls, реальная 4×4 modulation matrix на первом graph frame в Matrix scope с click/drag -8..+8, выбор row/col и ModWeight. SfxVoices: параметры через тот же row model. FX: sliders, FxBus, mute/solo/bypass; mixer синхронизирует duplicated state как keyboard path. Overview: timeline click/drag seek в Recording, wheel pan, Shift+wheel zoom, Esc восстанавливает GraphViewState. API Checklist: row zones, wheel и click ApplyCapability. Resource controls сохранены. Hover добавлен для parameter rows и matrix. Drag по parameter/matrix применяется на release и отменяется Esc без правки. CPU tests покрывают Patch row/library/matrix/cancel, SFX frequency, FX volume/mute/bypass, Overview seek/pan/zoom/cancel, API Checklist activation; keyboard/gamepad/fixed tick/native audio paths не изменены. AGENTS обновлён полным покрытием. Пройдены fmt/diff check, clippy --workspace --all-targets -D warnings, cargo test --workspace -- --test-threads=1 (252 Nomatod + 6 bin, 80 editor, 196 engine, integration/doc tests) и native editor --window-smoke (24 кадра, native_audio=true). git status чистый.'
created_at: 2027-01-01T18:14:47.1282053Z
updated_at: 2027-01-01T18:35:35.655025Z
completed_at: 2027-01-01T18:35:35.655025Z
reopened_at: null
deleted_at: null
---

Первая часть разложенной SUB-01MB8X5VQRT83H0Y22PFX44MJM. Через общий PointerDispatcher подключить Patches slider/operator/matrix/library controls, SfxVoices параметры, FX sliders/mute/solo/bypass и Overview timeline/wheel/zoom/remaining resources. Использовать существующие EditorAction/model methods, undo/redo и bounded zones; не менять keyboard/gamepad/fixed tick/audio. Добавить детерминированные CPU mapping/edit/cancel tests для каждого нового target. Обновить AGENTS с полным покрытием. Проверки fmt, clippy/test editor и workspace; коммит.

<!-- tasking-decompose:fingerprint=f40d7f8408c37b2a7230782b8909461749af071fb4a76f7ae8d45b706d537b87:index=0 -->
