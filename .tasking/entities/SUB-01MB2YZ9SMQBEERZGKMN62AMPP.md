---
schema: 1
id: SUB-01MB2YZ9SMQBEERZGKMN62AMPP
kind: subtask
title: Реализовать модель главного меню и паузы
priority: 20
parent: TSK-01MB1M17QC8NQVDA36HB2Z6DC0
result: 'Добавлен MenuController на CampaignScreens/CampaignFlow/FixedClock: начало и продолжение, выбор кампании, выход, пауза/возобновление, повтор, возврат к выбору оператора и переходы в настройки с возвратом в исходное меню. В CampaignFlow разрешён Restart из Paused без смены attempt_operator; MenuEvent::RestartAttempt подключает полный сброс LevelSession. Часы остановлены во всех неигровых состояниях, operator lock сохраняется до возврата между уровнями. Добавлены 3 unit-теста для keyboard/gamepad, continue/start/settings/quit, паузы без тиков, retry и смены оператора после возврата. Проверки: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (221 тест); cargo run -p nomatod -- --campaign-flow-smoke. Коммит 87b9814.'
created_at: 2026-12-30T07:52:27.1881891Z
updated_at: 2026-12-30T08:00:57.5854944Z
completed_at: 2026-12-30T08:00:57.5854944Z
reopened_at: null
deleted_at: null
---

Добавить состояния начала/продолжения, выбора кампании, выхода, паузы, повтора и возврата с keyboard/gamepad навигацией. Интегрировать с CampaignFlow и фиксированным шагом так, чтобы пауза останавливала симуляцию, повтор сбрасывал попытку, а меню не позволяло сменить оператора во время уровня. Покрыть переходы unit-тестами.

<!-- tasking-decompose:fingerprint=dbebdb2fc3ea6b92193c0778295f411d30060544a83cd35c9538ee877903b546:index=0 -->
