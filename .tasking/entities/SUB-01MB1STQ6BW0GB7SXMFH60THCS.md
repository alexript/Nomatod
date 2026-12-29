---
schema: 1
id: SUB-01MB1STQ6BW0GB7SXMFH60THCS
kind: subtask
title: Добавить односторонние и движущиеся платформы
priority: 10
parent: TSK-01MB1KRAXZ7BHBENKNJV55YYV0
depends_on:
    - SUB-01MB1STQ6BW0GB7SXMFE4J6R95
result: 'Добавлены PlatformWorld, KinematicCharacter, CharacterStep, Support, OneWayId и PlatformId. One-way принимает только падение сверху, пропускает прыжок снизу и поддерживает drop_through с таймером. Движущиеся платформы обновляют solid через set_solid, сохраняют delta и переносят riding персонажа; grounded проверяется support probe. Горизонтальное/вертикальное движение разделено, one-way и solid сравниваются по времени контакта; hazards и contacts объединяются. Добавлены 5 level-like тестов: тайлы+hazard для игрока/врага, прыжок снизу/посадка, перенос moving platform, одинаковые правила врага, drop-through до solid пола. Пройдены cargo fmt, Clippy -D warnings и cargo test --workspace (26 passed).'
created_at: 2026-12-29T21:03:19.7554681Z
updated_at: 2026-12-29T21:09:36.8959502Z
completed_at: 2026-12-29T21:09:36.8959502Z
reopened_at: null
deleted_at: null
---

Реализовать KinematicCharacter, односторонние платформы с посадкой только сверху, перенос движущейся платформой и стабильный grounded. Добавить граничные тесты и пять разных level-like сценариев для персонажа и врагов.

<!-- tasking-decompose:fingerprint=77dafb5f8a63b82f8c5f3292c6b1f9e1f0616c22f6022368535ec4c632f62a4e:index=1 -->
