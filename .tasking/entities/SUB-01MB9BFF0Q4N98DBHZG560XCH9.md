---
schema: 1
id: SUB-01MB9BFF0Q4N98DBHZG560XCH9
kind: subtask
title: Принять полный Neurocast specimen и покрытие
priority: 30
parent: TSK-01MB8N22B5WPD35KKV4DBCXJEF
depends_on:
    - SUB-01MB9BFF0Q4N98DBHZG55CM070
result: 'Выполнено коммитом b4e4831. Полное покрытие нормы проверено автоматически: 577 glyphs + 35 marks, все composition/mirror/scale references, top/center/below anchors, finite bounds/tessellation, positive advances и deterministic fallback. p/q исправлены на mirror_x_of без ручного дубля. Добавлена одна grayscale 1920x1080 specimen page target/visual-diagnostics/fonts/neurocast-specimen.svg с Latin/Cyrillic/Greek/digits/punctuation/currency/arrows/math/HUD в 18/24/40 px; PNG neurocast-specimen.png получен через headless Edge и визуально прочитан, строки не переполняются, апертуры/пары различимы. AGENTS.md содержит воспроизводимую команду Edge для SVG→PNG. Roboto и production selection не изменены. Зелёные: cargo fmt --all -- --check; CARGO_BUILD_JOBS=2 cargo clippy --workspace --all-targets -- -D warnings; CARGO_BUILD_JOBS=2 cargo test --workspace -- --test-threads=1 (252+6 Nomatod, 80 editor + integration, 205 syringa-p + integration/GPU, doc tests; два штатных ignored).'
created_at: 2027-01-01T19:26:26.3270504Z
updated_at: 2027-01-01T20:53:07.7928135Z
completed_at: 2027-01-01T20:53:07.7928135Z
reopened_at: null
deleted_at: null
---

Финальная часть TSK-01MB8N22B5WPD35KKV4DBCXJEF. Проверить 100% утверждённых ranges и все композиции/anchors/fallback, собрать одну читаемую specimen page через graphics::scene_to_svg в target/visual-diagnostics/fonts/ с Latin/Cyrillic/Greek/digits/punctuation/symbols в 18/24/40 px эквивалентах. Визуально прочитать результат через image/render доступным способом, при необходимости поправить ресурсы. Прогнать fmt, clippy --workspace --all-targets -D warnings, cargo test --workspace. Roboto resources и production font selection остаются для следующей задачи. Коммит с хешем/путями.

<!-- tasking-decompose:fingerprint=ad6de349b582a575a20fc8f5c7047c98e9e62d65962a65c3b4c165d8d2b8201b:index=3 -->
