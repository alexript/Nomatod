---
schema: 1
id: SUB-01MB2BK1F3QQJSC2CF7WG9562V
kind: subtask
title: Создать модели level/operator select и briefing
priority: 20
parent: TSK-01MB1M16SXR8HJ0K00YY14X24G
result: 'Добавлен `CampaignScreens`: LevelSelect на `MenuList` с прокруткой и disabled locked levels, шесть `OperatorCard` из реальных `Operator`/`BrigadeInventory` с profile HP, возрастом, описанием, цитатой, ролью, специализацией, run/jump и текущим loadout. `CampaignFlow` получил точный `select_operator(index)` и selected index; keyboard/gamepad действия синхронизируют меню и flow. Operator Confirm ведёт в Briefing, отдельный Confirm запускает Playing. `BriefingModel` типизирован только для title/summary/intel + два unknown, поэтому не раскрывает geometry/spawns. Тесты проверяют 32 уровня и scroll, unlocks, шесть профилей/возрасты/HP и redacted briefing. Пройдены fmt, Clippy `-D warnings`, 216 тестов. Коммит: `d819805 feat: add campaign selection screen models`.'
created_at: 2026-12-30T02:13:42.4995902Z
updated_at: 2026-12-30T02:18:39.4603179Z
completed_at: 2026-12-30T02:18:39.4603179Z
reopened_at: null
deleted_at: null
---

Связать CampaignFlow и UiNavigator: список открытых/закрытых уровней с прокруткой 30+, шесть карточек с возрастом, характером, параметрами, специализацией и loadout, подтверждение оператора до Briefing и подтверждение старта отдельно. Briefing использует только summary/intel и явные unknown-разрывы, не раскрывая geometry/spawns. Визуальная норма: DOC-01MB1TTCTZ8JMP3TX20P23GRKE, разделы 4, 5, 11, 13; профили: DOC-01MB1TN8CGKB5CP462DQTQPMDZ.

<!-- tasking-decompose:fingerprint=8b115253d1642628b27e9719225013b909f6e3746a1ff479d2eb08ac504bef1b:index=0 -->
