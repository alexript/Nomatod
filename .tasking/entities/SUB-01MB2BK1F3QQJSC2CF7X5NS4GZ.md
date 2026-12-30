---
schema: 1
id: SUB-01MB2BK1F3QQJSC2CF7X5NS4GZ
kind: subtask
title: Добавить векторный renderer и smoke экранов выбора
priority: 20
parent: TSK-01MB1M16SXR8HJ0K00YY14X24G
depends_on:
    - SUB-01MB2BK1F3QQJSC2CF7WG9562V
result: 'Добавлен `campaign_screens_visual`: vector/text renderer прокручиваемого LevelSelect, сетки шесть OperatorCard 3×2 и redacted Briefing с warning/unknown-разрывами. Роли, специализации, статусы и подписи добавлены в en.json. `--campaign-screens-smoke` использует реальные шесть профилей, движение и стартовые артефакты; keyboard/gamepad проходят LevelSelect→OperatorSelect→Briefing→Playing, выбирают Rin, проверяют ages/descriptions/equipment, открывают 13 из 32 уровней, прокручивают список и повторно запускают пройденный level.map0. Все 72 сцены (два viewport на действие) тесселлированы при 1920×1080 и 900×600; итоги ввода совпали. Пройдены fmt, Clippy `-D warnings`, 216 тестов и smoke. Коммит: `9594df1 feat: render campaign selection screens`.'
created_at: 2026-12-30T02:13:42.4995902Z
updated_at: 2026-12-30T02:25:35.3716028Z
completed_at: 2026-12-30T02:25:35.3716028Z
reopened_at: null
deleted_at: null
---

Отрисовать level list, шесть operator cards и redacted briefing векторными панелями/текстом. Добавить --campaign-screens-smoke: клавиатура и геймпад проходят LevelSelect→OperatorSelect→Briefing→Playing, прокрутка 30+ сохраняет фокус, повтор пройденного уровня доступен, возрасты/описания/экипировка соответствуют контенту, сцены тесселлируются при разных размерах.

<!-- tasking-decompose:fingerprint=8b115253d1642628b27e9719225013b909f6e3746a1ff479d2eb08ac504bef1b:index=1 -->
