---
schema: 1
id: SUB-01MB25GXDT6BGNFBTHKS97H78Q
kind: subtask
title: Добавить Arden visuals, локализацию и marksman smoke
priority: 20
parent: TSK-01MB1KRCPVYTQWC4E6TFK76VAP
depends_on:
    - SUB-01MB25GXDT6BGNFBTHKPVY07EH
result: Добавлены ArdenVisual и --marksman-smoke, коммит a491453. Узкий Precise rig дополнен длинной rifle line, вертикальным scope block и charge contour по DOC-01MB1TTCTZ8JMP3TX20P23GRKE; mesh tessellation и отличие amplitude/recoil от Balanced проверены. Три operator.arden.quote ключи загружаются из en locale. Реальный wgpu smoke проходит комнату до x28, поражает цель на 25 units обычным weak-point и charged special через CombatWorld, подтверждает focus spend/cooldown и vector rendering. Все стандартные проверки и 181 тест прошли.
created_at: 2026-12-30T00:27:41.3707374Z
updated_at: 2026-12-30T00:34:00.80615Z
completed_at: 2026-12-30T00:34:00.80615Z
reopened_at: null
deleted_at: null
---

Добавить узкий векторный rig с длинной винтовкой/прицельным блоком по DOC-01MB1TTCTZ8JMP3TX20P23GRKE, Precise анимацию и существующие короткие реплики. --marksman-smoke должен пройти тестовую комнату, поразить дальнюю цель обычным и special выстрелом, проверить ресурс/cooldown и отличие от другого профиля.

<!-- tasking-decompose:fingerprint=2a3a244c84268e26e40698639f0332f96c50f6f9ee29cb4b6338a09b2c03913f:index=1 -->
