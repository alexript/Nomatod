---
schema: 1
id: SUB-01MBADAV21HDTZZEB8QHN72YM4
kind: subtask
title: Передать resource behavior в runtime и мигрировать контент
priority: 30
parent: TSK-01MB8NCQZS1GAMXZ7CH239VCKN
depends_on:
    - SUB-01MBADAV21HDTZZEB8QG55QMVJ
result: 'EnemyActor::from_resource теперь собирает EnemyBehavior и AiParameters из Enemy: behavior.ai + attack.range/cooldown/damage. Common, biome1..5 и оба boss spawn используют общий constructor; прежние per-module constants и telegraph_ticks methods удалены. Все 24 enemy/boss JSON содержат прежние фактические patrol/gravity/fall и AI values, включая per-archetype telegraph. Новый runtime test проверяет AI/attack/movement mapping. Статический audit показывает оставшиеся literals только в defaults/tests/diagnostics. Зелёные 255 Nomatod lib tests, fmt, clippy -D warnings и полный workspace test --test-threads=1. Commit 5c4e23c.'
created_at: 2027-01-02T05:18:06.4019167Z
updated_at: 2027-01-02T06:14:06.2178065Z
completed_at: 2027-01-02T06:14:06.2178065Z
reopened_at: null
deleted_at: null
---

Часть TSK-01MB8NCQZS1GAMXZ7CH239VCKN. EnemyActor::new/enemy_ai должны получать все movement/AI параметры из enemy resource, без скрытых production constants; Default только для serde/tests. Записать текущие фактические значения всем common/biome1..5/boss enemies. Обновить loaders/references и tests. Поведение обязано остаться побитово/потиково неизменным. Зелёные fmt/clippy/tests, коммит.

<!-- tasking-decompose:fingerprint=55b4541eaf6a48e87e8336b7748799ac6dfb7d0b809d0773cc2df5c96ab77277:index=1 -->
