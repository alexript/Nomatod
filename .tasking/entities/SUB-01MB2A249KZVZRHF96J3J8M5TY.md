---
schema: 1
id: SUB-01MB2A249KZVZRHF96J3J8M5TY
kind: subtask
title: Реализовать DSP delay, reverb и distortion
priority: 20
parent: TSK-01MB1KYB4P8NC59EZ9RT8V67JK
result: 'Добавлен `syringa-p::audio::AudioEffects` с независимыми Music/Sfx каналами, sends и bypass для Delay/Reverb/Distortion. Stereo delay использует заранее выделенный кольцевой буфер до 1,5 с и feedback с жёстким пределом 0,85; reverb — 4 comb + 2 all-pass фильтра на канал; distortion — нормированный tanh с drive/mix. Все параметры санитизируются, входные NaN/Inf заменяются нулём, выход ограничен [-1,1], processing не выделяет память. Тесты подтверждают различимость трёх эффектов, точный dry bypass, chunk-invariance комбинированной цепочки и граничные параметры. Пройдены fmt, Clippy `-D warnings` и все 209 тестов workspace. Коммит: `6ef58fd feat: add realtime audio effect processors`.'
created_at: 2026-12-30T01:46:59.7630674Z
updated_at: 2026-12-30T01:51:19.1679531Z
completed_at: 2026-12-30T01:51:19.1679531Z
reopened_at: null
deleted_at: null
---

Добавить в syringa-p экономичные stereo delay с ограниченным feedback, reverb на comb/all-pass фильтрах и distortion. Параметры должны санитизироваться, bypass сохранять dry-сигнал, буферы выделяться заранее, выход быть finite/bounded. Добавить модульные тесты различимости, chunk-invariance и граничных параметров.

<!-- tasking-decompose:fingerprint=f1d630903aa7f91e97450ab5fef785dbf2d01e508c4cfc989d287cc92a0edd30:index=0 -->
