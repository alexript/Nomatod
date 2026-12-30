---
schema: 1
id: TSK-01MB1M19K8JFMVMJQ9TEGH0PKE
kind: task
title: Проверить цикл эксперимента и повторного прохождения
priority: 30
parent: STO-01MB1KJXA5QV4PXD3A8XYZWHMN
depends_on:
    - TSK-01MB1KV5QQT3RPM8CS31Q2RA9Y
    - TSK-01MB1M16SXR8HJ0K00YY14X24G
    - TSK-01MB1M178H2M5JJ08EWS2MGMC0
    - TSK-01MB1M1920MRKG76HP85ZX7GAG
result: 'Выполнен playtest цикла эксперимента и повторного прохождения. --experiment-smoke проверяет неполный briefing без exact enemy/artifact IDs, реальную смерть первой попытки, смену Arden на Mira и Arc Prism между попытками, увеличение урона выстрела, запрет смены оператора и экипировки других членов бригады во время попытки, успешную эвакуацию и разблокировку ровно следующего уровня. Повторная разблокировка артефакта и повторное сохранение не дублируют прогресс: completed=1, unlocked=2, artifacts=1, loadouts=6. Сценарий добавлен в regression (30 headless scenarios). Проверки: fmt, clippy -D warnings, cargo test --workspace (305 тестов), regression. Коммит 90855a7.'
created_at: 2026-12-29T19:22:03.7526411Z
updated_at: 2026-12-30T14:27:40.9603068Z
completed_at: 2026-12-30T14:27:40.9603068Z
reopened_at: null
deleted_at: null
---

Провести playtest неполного briefing, выбора оператора, неудачи, изменения экипировки/оператора между попытками и использования обнаруженных знаний. Убедиться, что находки и прогресс не дублируются ошибочно. Критерий: игрок получает достаточно обратной связи для осмысленного следующего выбора, но полная информация о новом уровне заранее не раскрывается.
