---
schema: 1
id: TSK-01MB8NCSB07CTN8HJVHW8GSXKT
kind: task
title: Реализовать панели параметров врагов, оружия, артефактов, операторов
priority: 30
parent: STO-01MB8NBS3GV92GKXPM3NSQBTRY
depends_on:
    - TSK-01MB8NCRQKD8803BKPT0X9YGQE
created_at: 2027-01-01T13:00:29.9208507Z
updated_at: 2027-01-01T13:00:40.4658907Z
completed_at: null
reopened_at: null
deleted_at: null
---

Третья задача истории STO-01MB8NBS3GV92GKXPM3NSQBTRY. Панели параметров и поведения всех типов сущностей — ядро требования пользователя.

Требования:
1. Панель врага/босса: health, boss-флаг; movement (kind ground/flying/stationary, speed, acceleration, jump_speed); behavior (patrol_radius, gravity, max_fall_speed) и ai (detection_range, field_of_view_degrees, memory_ticks, telegraph_ticks, attack_ticks, hurt_ticks, invulnerability_ticks) — каждая правится, диапазоны из валидатора задачи 1; список attacks (damage amount/kind, cooldown_ticks, range) и projectile (speed, radius, lifetime_ticks, piercing) с добавлением/удалением атак; drops; resistances и min/max multiplier (из каталога привязок); привязка behavior_id.
2. Панель оружия: damage, fire_mode (цикл вариантов), cooldown_ticks, energy_per_shot, projectile; панель артефакта: эффекты/параметры, совместимость, редкость; панель оператора: статы и специализация.
3. Все числовые поля — списком строк «label: value» с пошаговым +/- (клавиатура/геймпад) и прямым вводом; невалидные значения не блокируют ввод, но помечают документ ошибкой валидации (список в status); валидное сохранение блокируется при ошибках.
4. Undo/redo (Ctrl+Z/Ctrl+Y) покрывает каждое поле и структурные правки (добавление/удаление атаки); revert Ctrl+R откатывает к сохранённому.
5. Предпросмотр: мини-сцена силуэта/параметров сущности (векторный, по appearance/данным), без растровых изображений; для-projectile — траектория-схема.
6. Юнит-тесты маппинга полей: каждое поле схемы имеет строку-редактор и обратную запись (round-trip JSON → модель → правка → JSON без потерь полей).

Критерии готовности:
- Все поля из задачи 1 доступны для правки в UI; правка → Ctrl+S → файл атомарно обновлён и проходит строгий валидатор nomatod.
- Геймпад-навигация всех панелей проверена тестами состояний (без окна).
- fmt/clippy/test workspace зелёные; коммит с хешем.
