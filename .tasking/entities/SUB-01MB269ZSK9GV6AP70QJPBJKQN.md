---
schema: 1
id: SUB-01MB269ZSK9GV6AP70QJPBJKQN
kind: subtask
title: Добавить Tessa visuals и bombardier smoke
priority: 20
parent: TSK-01MB1KRD9AYM3C91KT9Y893TKQ
depends_on:
    - SUB-01MB269ZSK9GV6AP70QHVZXP3A
result: Добавлены TessaVisual и --bombardier-smoke, коммит 0c1cb85. Heavy rig содержит широкий корпус, два orange баллона и короткий крупный barrel по DOC-01MB1TTCTZ8JMP3TX20P23GRKE; проверены mesh и отличие recoil/posture от Graceful. Реплики Tessa загружены из locale. Smoke сравнивает charge 1/40 по высоте дуги, выполняет реальные floor explosions и Explosive AoE по двум целям, запускает cluster, тратит ammo и проходит комнату; wall contacts дополнительно покрыты unit test. Все стандартные проверки и 188 тестов прошли.
created_at: 2026-12-30T00:41:22.9957453Z
updated_at: 2026-12-30T00:48:52.5694978Z
completed_at: 2026-12-30T00:48:52.5694978Z
reopened_at: null
deleted_at: null
---

Добавить Heavy rig с широким корпусом, двумя баллонами и коротким стволом по DOC-01MB1TTCTZ8JMP3TX20P23GRKE, реплики и --bombardier-smoke: разные дуги, столкновение со стеной/полом, AoE по группе/броне, ammo и прохождение комнаты.

<!-- tasking-decompose:fingerprint=03c9cf7952bdc496ba652235eefdb23c2d4a9601b407847d8a48850579aa047e:index=1 -->
