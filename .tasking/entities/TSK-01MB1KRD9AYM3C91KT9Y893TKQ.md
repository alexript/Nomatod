---
schema: 1
id: TSK-01MB1KRD9AYM3C91KT9Y893TKQ
kind: task
title: Реализовать бомбардира
priority: 20
parent: STO-01MB1KJVXK60HGAN2AF535ZNW4
depends_on:
    - TSK-01MB1KNECBR8KAZD4EY85B1S6P
    - TSK-01MB1KRC2NEPSTKS07MK03HCYG
    - TSK-01MB1KRCCP7A135AF2ZBV8W0NF
result: 'Бомбардир Tessa завершён. Коммит e103df9: HP125/Heavy, charge-controlled mortar arcs, gravity/fuse и реальные collision contacts, Explosive AreaAttack, anti-armor multiplier, ammo/cooldown и cluster special. Коммит 0c1cb85: широкий векторный rig с двумя баллонами/коротким стволом, локализованные реплики и --bombardier-smoke. Проверены разные дуги, детонация от пола/стены, AoE по группе, ammo/cluster и прохождение комнаты. Все стандартные проверки и 188 тестов прошли.'
created_at: 2026-12-29T19:17:12.6189009Z
updated_at: 2026-12-30T00:49:01.6836862Z
completed_at: 2026-12-30T00:48:52.5694978Z
reopened_at: null
deleted_at: null
---

Добавить баллистические/разрывные боеприпасы, контроль дуги и области поражения, ограничения боезапаса или темпа, совместимость, векторный риг, пластику и реплики. Критерий: взрывы корректно взаимодействуют с геометрией и врагами, оператор проходит тестовую комнату и имеет выраженную роль против групп/брони.
