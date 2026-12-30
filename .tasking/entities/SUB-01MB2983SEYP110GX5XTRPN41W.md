---
schema: 1
id: SUB-01MB2983SEYP110GX5XTRPN41W
kind: subtask
title: Добавить сквозной keyboard/gamepad smoke вертикального среза
priority: 10
parent: TSK-01MB1KRBSS9K6BVANS1JDZB2A1
depends_on:
    - SUB-01MB2983SEYP110GX5XQW7HTKA
result: 'Добавлен `VerticalSliceInput::from_controls` с реальными keyboard/gamepad bindings, переходами JustPressed и аналоговой осью LeftX. Создан `--vertical-slice-smoke`: bot проходит первая попытка с остановкой на барьере, прыжком, получением урона и смертью от Skitter; нажимает Restart; во второй попытке преодолевает барьер, дважды стреляет и убивает врага, подбирает/экипирует стабилизатор и достигает эвакуации за 964 fixed ticks. Сценарий запущен на клавиатуре и геймпаде при sparse/dense render schedules; итоговые позиции, HP, состояния AI, арсенал, события и число ticks полностью совпали во всех четырёх прогонах. Векторная сцена тесселлируется при каждом render. Пройдены fmt, Clippy `-D warnings`, все 206 тестов и smoke. Коммит: `6e36fc8 test: add vertical slice input regression`.'
created_at: 2026-12-30T01:32:47.2785271Z
updated_at: 2026-12-30T01:45:17.5353906Z
completed_at: 2026-12-30T01:45:17.5353906Z
reopened_at: null
deleted_at: null
---

Добавить регрессионный сценарий от запуска комнаты до эвакуации: реальные действия клавиатуры и геймпада, движение/прыжок, столкновение с геометрией, атака и смерть врага, подбор/экипировка артефакта, получение урона и смерть игрока с повторной попыткой, затем успешная эвакуация. Проверить независимость результата от render FPS.

<!-- tasking-decompose:fingerprint=d7a9a9e4a328f548e322a4436b8bc1f0faec1eda711b3e1ed3e5536dd95eb9c2:index=1 -->
