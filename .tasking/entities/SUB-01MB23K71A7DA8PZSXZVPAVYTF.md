---
schema: 1
id: SUB-01MB23K71A7DA8PZSXZVPAVYTF
kind: subtask
title: Реализовать данные и runtime интерактивных объектов
priority: 20
parent: TSK-01MB1KRBGZYSJ6YH3QHY2GKTJV
result: 'Добавлен data-driven WorldInteractions, коммит 77876dc. Level получил serde-default interactives (старый JSON совместим): Trigger(message/targets), Pickup(artifact), Door(initially_open), Checkpoint(spawn), BossZone(enemy); существующая extraction преобразуется в общий runtime. Validator проверяет ID/reserved extraction, зоны/spawn, artifact/enemy refs и door targets. Fixed-tick step выдаёт Entered/Exited/Triggered/PickedUp/DoorChanged/CheckpointReached/BossEntered/BossExited/Evacuated для логики/UI/аудио. CollisionWorld поддерживает enabled solids; двери управляют реальными colliders. reset_after_death сохраняет collected artifacts/checkpoint и сбрасывает inside/doors/boss/extraction; restart очищает всё. Четыре interaction теста и collider test проходят; все стандартные проверки зелёные, 170 тестов.'
created_at: 2026-12-29T23:53:59.5943477Z
updated_at: 2026-12-29T23:58:55.4491743Z
completed_at: 2026-12-29T23:58:55.4491743Z
reopened_at: null
deleted_at: null
---

Расширить Level обратимо совместимым списком data-driven объектов: custom trigger, pickup, door, checkpoint, boss zone; использовать существующую extraction. Добавить валидацию ссылок/ID, fixed-tick enter/exit/interact события, дверные solid colliders, persistent pickups и корректный respawn/full reset.

<!-- tasking-decompose:fingerprint=2768e4435cf56242b841259535dbe874c8bde9d19c071c798528dbd6e9257dab:index=0 -->
