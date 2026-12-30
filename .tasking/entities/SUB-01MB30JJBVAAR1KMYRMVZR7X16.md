---
schema: 1
id: SUB-01MB30JJBVAAR1KMYRMVZR7X16
kind: subtask
title: Создать модель экранов результатов
priority: 20
parent: TSK-01MB1M1851XASNAZKF0MQ1FVF5
result: 'Добавлены ResultModel/ResultScreen для смерти, эвакуации и финала: фактическая причина смерти, попытка, оператор и collected_artifacts. Retry через CampaignFlow и публичный VerticalSliceRoom::restart_attempt полностью сбрасывает комнату с сохранением operator lock; continue/return переводят в LevelSelect/CampaignComplete. CampaignFlow поддерживает Restart из Results/CampaignComplete и Continue из финала. Три unit-теста проверяют предметы, keyboard/gamepad retry, эвакуацию и финал. Проверки: fmt/clippy, cargo test --workspace (230 тестов), --campaign-flow-smoke и --vertical-slice-smoke. Коммит f07dc96.'
created_at: 2026-12-30T08:20:27.1317529Z
updated_at: 2026-12-30T08:31:22.1550333Z
completed_at: 2026-12-30T08:31:22.1550333Z
reopened_at: null
deleted_at: null
---

Добавить модели смерти, эвакуации и финала кампании, использующие фактические collected_artifacts, причину смерти, попытку и награды текущего уровня. Реализовать retry/continue переходы через CampaignFlow с корректным сбросом состояния и сохранением operator lock; проверить состав найденных предметов unit-тестами.

<!-- tasking-decompose:fingerprint=df4fdada157078015cdc604bc3dd8df5b544e73403806a3be2019225d24afeac:index=1 -->
