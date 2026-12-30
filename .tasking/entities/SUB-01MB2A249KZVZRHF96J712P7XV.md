---
schema: 1
id: SUB-01MB2A249KZVZRHF96J712P7XV
kind: subtask
title: Интегрировать music/SFX effect sends и профилирование
priority: 20
parent: TSK-01MB1KYB4P8NC59EZ9RT8V67JK
depends_on:
    - SUB-01MB2A249KZVZRHF96J3J8M5TY
result: '`StereoMixer::mix_buses` разделяет Music и Sfx без изменения прежнего combined mix; FM добавляется в Music. `AudioOutput` выделяет scratch-буферы один раз, обрабатывает обе шины через `AudioEffects`, смешивает и ограничивает результат; добавлены realtime-команды для sends, Delay/Reverb/Distortion parameters и bypass. `EffectProfile` считает frames, non-finite inputs, clamp events и maximum amplitude. Добавлен `--audio-effects-smoke`: полный mixer+FM+effects pipeline совпадает при разных chunk sizes, эффекты различимы, bypass работает, Music и Sfx обработали по 12000 frames с нулём клиппинга; sends/bypass применены в реальном Qualcomm audio output 48 кГц. Прежние `--audio-smoke` и `--fm-smoke` также прошли. Пройдены fmt, Clippy `-D warnings` и 210 тестов. Коммит: `11d0221 feat: route audio buses through realtime effects`.'
created_at: 2026-12-30T01:46:59.7630674Z
updated_at: 2026-12-30T01:58:14.8729432Z
completed_at: 2026-12-30T01:58:14.8729432Z
reopened_at: null
deleted_at: null
---

Разделить mixer на music/SFX bus, применить AudioEffects к обеим включая FM, добавить команды AudioOutput для sends/параметров/bypass и счётчики обработки/ограничения/NaN. Добавить --audio-effects-smoke с различимыми сигналами, отключением эффектов, разными chunk sizes и проверкой bounded finite output.

<!-- tasking-decompose:fingerprint=f1d630903aa7f91e97450ab5fef785dbf2d01e508c4cfc989d287cc92a0edd30:index=1 -->
