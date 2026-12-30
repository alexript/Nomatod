---
schema: 1
id: TSK-01MB1KV70HSZ0ZQVZEFVNYK1CA
kind: task
title: Создать четырёх уникальных врагов уровня 1
priority: 30
parent: STO-01MB1KJW99M4BN5A4440KBDW3D
depends_on:
    - TSK-01MB1KNECBR8KAZD4EY85B1S6P
    - TSK-01MB1KV6C9P48JWCBHPP4131X1
result: 'Четыре уникальных врага уровня 1 реализованы через три подзадачи. Pouncer, Evader, ZoneWarden и Guardian имеют разные движение/атаки, tutorial HP/damage бюджеты, векторные силуэты и процедурные телеграфы/анимации. Data-driven спавны присутствуют только на уровне 1 в tutorial order; validate_biome1_levels и доля 4/5 уникальных типов проверены. --biome1-enemies-smoke подтверждает реальные спавны, реакции на платформы/дистанцию/урон и vector scenes; --vertical-slice-smoke, --level-loader-smoke, --enemy-smoke и --vector-smoke зелёные. fmt/clippy и 238 workspace-тестов пройдены. Коммиты: e243102, 4bb3f87, cec4739.'
created_at: 2026-12-29T19:18:44.4977441Z
updated_at: 2026-12-30T09:15:02.6670799Z
completed_at: 2026-12-30T09:14:51.6040551Z
reopened_at: null
deleted_at: null
---

Добавить четыре новых архетипа с разными силуэтами, перемещением и атаками для первого биома; простые recolor/изменения характеристик отдельными типами не считаются. Настроить обучающую сложность и векторные анимации по своду стиля. Критерий: все четыре появляются только на уровне 1 и обеспечивают разные реакции игрока.
