---
schema: 1
id: SUB-01MB2A249KZVZRHF96J712P7XV
kind: subtask
title: Интегрировать music/SFX effect sends и профилирование
priority: 20
parent: TSK-01MB1KYB4P8NC59EZ9RT8V67JK
depends_on:
    - SUB-01MB2A249KZVZRHF96J3J8M5TY
created_at: 2026-12-30T01:46:59.7630674Z
updated_at: 2026-12-30T01:46:59.7630674Z
completed_at: null
reopened_at: null
deleted_at: null
---

Разделить mixer на music/SFX bus, применить AudioEffects к обеим включая FM, добавить команды AudioOutput для sends/параметров/bypass и счётчики обработки/ограничения/NaN. Добавить --audio-effects-smoke с различимыми сигналами, отключением эффектов, разными chunk sizes и проверкой bounded finite output.

<!-- tasking-decompose:fingerprint=f1d630903aa7f91e97450ab5fef785dbf2d01e508c4cfc989d287cc92a0edd30:index=1 -->
