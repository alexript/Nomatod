---
schema: 1
id: SUB-01MB2763WMBCMGJST0WCSXGFMC
kind: subtask
title: Добавить Ivo visuals и roboticist smoke
priority: 20
parent: TSK-01MB1KRDXJFDNWEKVPF127CFFK
depends_on:
    - SUB-01MB2763WMBCMGJST0WBGYMDR5
result: Добавлены IvoVisual и --roboticist-smoke, коммит 3d61110. Mechanical rig содержит отдельный rectangular blue backpack, две антенны разной высоты и независимые open-diamond drones по DOC-01MB1TTCTZ8JMP3TX20P23GRKE; mesh и отличие от Aggressive проверены. Реплики Ivo загружены из locale. Реальный smoke разворачивает ровно 2, отклоняет третий, получает Electric fire/hit, подтверждает свободный player path, дожидается Expired после lifetime и проходит комнату. Wall collision дополнительно проверен unit test. Все стандартные проверки и 196 тестов прошли.
created_at: 2026-12-30T00:56:44.6925546Z
updated_at: 2026-12-30T01:01:59.4118815Z
completed_at: 2026-12-30T01:01:59.4118815Z
reopened_at: null
deleted_at: null
---

Добавить Mechanical rig с прямоугольным ранцем, двумя разными антеннами и отдельным дроном по DOC-01MB1TTCTZ8JMP3TX20P23GRKE, реплики и --roboticist-smoke: лимит/срок жизни, выстрелы по цели, столкновения и неблокирование пути, прохождение комнаты.

<!-- tasking-decompose:fingerprint=ccf3c81a24fcb5df1053df76787964870f2b32e4f22e3fe8a47e333b90477ed8:index=1 -->
