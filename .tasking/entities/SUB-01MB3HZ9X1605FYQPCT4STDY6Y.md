---
schema: 1
id: SUB-01MB3HZ9X1605FYQPCT4STDY6Y
kind: subtask
title: Реализовать GameFeedback и маппинг событий
priority: 20
parent: TSK-01MB1M18KKFRE76DDHMNHXCQ4J
result: 'Реализован GameFeedback: VerticalSliceEvent и новое BossEngaged маппятся на шесть различимых FM-атак, SFX, процедурные частицы, CharacterAnimation, ScreenEffects, динамические тени и MusicDirector. Нулевая интенсивность отключает декоративные частицы, но сохраняет телеграфы, звук, музыку и векторную геометрию. Offline audio ограничен [-1,1]. Unit-тесты подтверждают шесть специализаций, boss/evacuation markers и настройки эффектов. Проверки: fmt, clippy -D warnings, cargo test --workspace (305 тестов), vertical-slice/sequencer smoke. Коммит 406e74b.'
created_at: 2026-12-30T13:24:30.2410435Z
updated_at: 2026-12-30T13:29:06.232412Z
completed_at: 2026-12-30T13:29:06.232412Z
reopened_at: null
deleted_at: null
---

Реализовать GameFeedback: маппинг VerticalSliceEvent и BossEngaged на шесть атак, FM SFX, частицы, анимацию, фильтры/тени и MusicDirector; unit-тесты специализаций и настроек.

<!-- tasking-decompose:fingerprint=05a800f8f013063051daa89b17c6d3049b6e42a86e49afd233165727008e1f58:index=0 -->
