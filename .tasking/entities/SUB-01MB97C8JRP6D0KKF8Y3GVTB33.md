---
schema: 1
id: SUB-01MB97C8JRP6D0KKF8Y3GVTB33
kind: subtask
title: Подключить mouse controls Patches, SfxVoices, FX и Overview
priority: 30
parent: TSK-01MB8J7TRMSSW9VJJZHRS53P9G
created_at: 2027-01-01T18:14:47.1282053Z
updated_at: 2027-01-01T18:14:47.1282053Z
completed_at: null
reopened_at: null
deleted_at: null
---

Первая часть разложенной SUB-01MB8X5VQRT83H0Y22PFX44MJM. Через общий PointerDispatcher подключить Patches slider/operator/matrix/library controls, SfxVoices параметры, FX sliders/mute/solo/bypass и Overview timeline/wheel/zoom/remaining resources. Использовать существующие EditorAction/model methods, undo/redo и bounded zones; не менять keyboard/gamepad/fixed tick/audio. Добавить детерминированные CPU mapping/edit/cancel tests для каждого нового target. Обновить AGENTS с полным покрытием. Проверки fmt, clippy/test editor и workspace; коммит.

<!-- tasking-decompose:fingerprint=f40d7f8408c37b2a7230782b8909461749af071fb4a76f7ae8d45b706d537b87:index=0 -->
