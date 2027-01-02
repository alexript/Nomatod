---
schema: 1
id: BUG-01MBAK2MSM9F5JM03B34KWWKC9
kind: bug
title: Устранить лаги и высокий расход ресурсов в меню выбора оператора
priority: 30
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
created_at: 2027-01-02T06:58:29.3001497Z
updated_at: 2027-01-02T06:58:29.3001497Z
completed_at: null
reopened_at: null
deleted_at: null
---

Пользователь сообщает: меню выбора оператора потребляет слишком много ресурсов, выбор оператора заметно лагает.

Контекст: похожие заикания в этом же экране уже исправлялись в BUG-01MB8PRRR97E7PJXCBBQNMQD9R (коммит dd8ed0c: кэш glyph outlines в VectorFont, Frame::use_cached_mesh с инвалидацией по командам/камере/effects, --operator-menu-smoke). После этого менялись: миграция аудио на AudioWorker (2b735b1), подгонка экранов выбора уровня/оператора/briefing под фирменный шрифт (1a9d81b: размеры ролей, переносы, высоты строк) и общий layout общих панелей. Возможна регрессия инвалидации кэша mesh/текстов или новый тяжёлый путь отрисовки карточек.

Требуется:
1. Воспроизвести именно экран выбора оператора и измерить: update/render timing по кадрам, hit/miss кэша mesh и glyph outlines, время tessellation/scene build, ApplicationAudio worker pump, callback budget/underrun через существующий `cargo run -p nomatod -- --operator-menu-smoke` (debug и release). Сравнить с главным меню и другими экранами.
2. Локализовать корневую причину: повторная per-frame tessellation/outline, слишком частая инвалидация кэша, новые тяжёлые элементы карточек (тексты, портреты, счётчики), удлинённые строки локализации, влияние fixed-tick catch-up или аудио worker.
3. Устранить причину без ослабления критериев (кэширование/инкрементальность/уменьшение работы за кадр, а не отключение функций); игровой результат и навигация клавиатурой/геймпадом не меняются.

Критерий: подтверждённая корневая причина устранена; выбор оператора без заметных лагов (render mean в пределах кадра 60 FPS, без провалов-спиралей); --operator-menu-smoke: 0 underrun/rebuffer/budget/stream/pump errors, кэш-хиты подтверждены; повторный запуск после навигации не деградирует. fmt/clippy -D warnings/cargo test --workspace зелёные, native Windows сценарий проверен. Ресурсоёмкие проверки последовательно: CARGO_BUILD_JOBS<=2, --test-threads=1, без параллельных GPU device и вложенных сборок с общим target.
