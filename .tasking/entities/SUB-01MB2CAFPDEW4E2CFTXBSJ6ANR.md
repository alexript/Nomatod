---
schema: 1
id: SUB-01MB2CAFPDEW4E2CFTXBSJ6ANR
kind: subtask
title: Создать модель арсенала и экипировки бригады
priority: 20
parent: TSK-01MB1M178H2M5JJ08EWS2MGMC0
result: 'Добавлен `ArsenalScreen`/`ArsenalModel`: двухпанельная навигация по операторам и найденным артефактам, quality/slot/effect, efficiency и CompatibilityFeedback, equipped/enabled/disabled reasons, итоговые OperatorStats и сообщения о rejection. `BrigadeInventory` теперь предоставляет clone definition, evaluate_artifact и stats_for, оставаясь источником permissions и экипировки. Keyboard/gamepad actions переключают панели, фокус и подтверждают выбор; между уровнями выбирается и экипируется вся бригада, в уровне выбор всех операторов disabled и редактируется только активный. Тесты подтверждают Arc Prism для Mira, рост energy recovery от Echo Coil и level locks. Пройдены fmt, Clippy `-D warnings`, 218 тестов. Коммит: `cc3a368 feat: add brigade arsenal screen model`.'
created_at: 2026-12-30T02:26:30.7333379Z
updated_at: 2026-12-30T02:31:05.2767951Z
completed_at: 2026-12-30T02:31:05.2767951Z
reopened_at: null
deleted_at: null
---

Построить навигацию по шести операторам и найденным артефактам с качеством, эффектами, compatibility feedback, disabled reasons и итоговыми OperatorStats. Использовать BrigadeInventory как источник разрешений: между уровнями вся бригада, в уровне только активный оператор и запрет смены персонажа. Визуальная норма: DOC-01MB1TTCTZ8JMP3TX20P23GRKE, разделы 4, 5, 11, 13.

<!-- tasking-decompose:fingerprint=6d1ca4c36b68a92e4d945a4097fd775194082897a52aa5d95f30242bb123dfa6:index=0 -->
