---
schema: 1
id: SUB-01MB257C86WAT9VMJQS9ZB85F6
kind: subtask
title: Реализовать автомат состояний кампании
priority: 10
parent: TSK-01MB1KY6HFKK61HCW3HVF9NEX6
result: Добавлен CampaignFlow, коммит 2f4ecdb. Checked FlowCommand transitions покрывают MainMenu→LevelSelect→OperatorSelect/Equipment→Briefing→Playing↔Paused, Dead/retry или Cancel к смене оператора, Evacuated→Results→next/CampaignComplete. Хранит unlocked/completed levels, selected level/operator и attempt_operator; BrigadeInventory start/finish/select вызывается только в допустимых фазах. Retry сохраняет оператора, Cancel после смерти разрешает другого, select_level блокирует locked index. Unit test проходит equipment/briefing/pause/death/operator change/evacuation/next unlock. Все стандартные проверки и 178 тестов прошли.
created_at: 2026-12-30T00:22:28.8709858Z
updated_at: 2026-12-30T00:24:44.9439695Z
completed_at: 2026-12-30T00:24:44.9439695Z
reopened_at: null
deleted_at: null
---

Добавить MainMenu/LevelSelect/OperatorSelect/Equipment/Briefing/Playing/Paused/Dead/Results/CampaignComplete с checked transitions, unlocked levels, locked attempt operator и интеграцией BrigadeInventory phases. Поддержать retry, выход к смене оператора, evacuation/results и next unlock.

<!-- tasking-decompose:fingerprint=fb871e36a5f2459f448b99359d4fc2ca25f548ac7e29a8832fa966116d7fd03f:index=0 -->
