---
schema: 1
id: SUB-01MB233AGDBJ57FZENC7RKEEBY
kind: subtask
title: Реализовать fixed-tick игровую камеру
priority: 20
parent: TSK-01MB1KNETETX7YDGQ4E25PA206
result: Добавлен crates/syringa-p/src/graphics/camera.rs, коммит 91c1aa7. GameCamera выполняет fixed-dt exponential follow с разными horizontal/vertical rates, velocity look-ahead с ограничением, snap и aspect-aware resize. Level Aabb ограничивает базовый и итоговый render center с учётом world_height/viewport; маленькая карта центрируется. Screen shake использует изолированный seedable RNG, bounded strength/intensity, exponential decay и disable; после shake center повторно clamped, поэтому пустота за картой не видна. Шесть тестов покрывают границы+shake, маленькую карту, portrait resize, look-ahead, детерминизм и intensity/disable/decay. Стандартные проверки прошли, 162 теста.
created_at: 2026-12-29T23:45:18.8617425Z
updated_at: 2026-12-29T23:48:23.4788173Z
completed_at: 2026-12-29T23:48:23.4788173Z
reopened_at: null
deleted_at: null
---

Добавить следование за целью, look-ahead от скорости, экспоненциальное сглаживание на fixed dt, жёсткие границы карты с учётом viewport/aspect и screen shake с seedable RNG, затуханием, intensity и отключением. Покрыть маленькие карты, resize, детерминизм и отсутствие пустоты тестами.

<!-- tasking-decompose:fingerprint=cb061396e6f9c4b1257bc212200b1a052058cafa72638a86a3a63f292d78e7a8:index=0 -->
