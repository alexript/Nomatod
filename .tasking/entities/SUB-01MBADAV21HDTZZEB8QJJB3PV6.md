---
schema: 1
id: SUB-01MBADAV21HDTZZEB8QJJB3PV6
kind: subtask
title: Доказать неизменность simulation и завершить grep-аудит
priority: 30
parent: TSK-01MB8NCQZS1GAMXZ7CH239VCKN
depends_on:
    - SUB-01MBADAV21HDTZZEB8QHN72YM4
created_at: 2027-01-02T05:18:06.4019167Z
updated_at: 2027-01-02T05:18:06.4019167Z
completed_at: null
reopened_at: null
deleted_at: null
---

Часть TSK-01MB8NCQZS1GAMXZ7CH239VCKN. Снять regression/vertical-slice baseline текущего кода и сравнить после миграции по идентичным signatures/results. Выполнить grep-аудит AiParameters/EnemyBehavior и всех hidden constants, закрыть старую/новую десериализацию и strict registry. Обновить inventory/result родителя, прогнать fmt/clippy/workspace tests и нужные smoke с ресурсным ограничением, закоммитить финальные исправления.

<!-- tasking-decompose:fingerprint=55b4541eaf6a48e87e8336b7748799ac6dfb7d0b809d0773cc2df5c96ab77277:index=2 -->
