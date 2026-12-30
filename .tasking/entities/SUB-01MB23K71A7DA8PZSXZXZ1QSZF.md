---
schema: 1
id: SUB-01MB23K71A7DA8PZSXZXZ1QSZF
kind: subtask
title: Добавить векторное отображение и interaction smoke
priority: 20
parent: TSK-01MB1KRBGZYSJ6YH3QHY2GKTJV
depends_on:
    - SUB-01MB23K71A7DA8PZSXZVPAVYTF
result: 'Добавлены универсальные векторные маркеры и --interaction-smoke, коммит 37e79d8. Маркеры по DOC-01MB1TTCTZ8JMP3TX20P23GRKE: cyan pickup circle, amber trigger diamond, door open/closed geometry, checkpoint diamond/ring, boss danger triangle, extraction open arc и zone outlines. Добавлен Action::Interact (E/gamepad East) в Action::ALL/defaults/gameplay context. Smoke сначала пропускает настоящий Input через ControlSettings и открывает data-driven door, затем реальный wgpu цикл выполняет pickup/checkpoint/boss/door/extraction, death, respawn на checkpoint с persistent artifact, повторные взаимодействия и full retry с очисткой. Получено 2 pickup, 2 evacuation, 3+ boss/door cycles; события применяются к LevelSession. Все стандартные проверки, 170 тестов и --input-smoke прошли.'
created_at: 2026-12-29T23:53:59.5943477Z
updated_at: 2026-12-30T00:03:27.6035736Z
completed_at: 2026-12-30T00:03:27.6035736Z
reopened_at: null
deleted_at: null
---

Добавить универсальные векторные маркеры объектов по DOC-01MB1TTCTZ8JMP3TX20P23GRKE и --interaction-smoke: pickup/door/checkpoint/boss/extraction, реальный ввод interaction, смерть/respawn и полный retry. Проверить события для логики/UI/аудио и отсутствие специального кода карты.

<!-- tasking-decompose:fingerprint=2768e4435cf56242b841259535dbe874c8bde9d19c071c798528dbd6e9257dab:index=1 -->
