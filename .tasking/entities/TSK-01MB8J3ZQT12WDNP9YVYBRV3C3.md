---
schema: 1
id: TSK-01MB8J3ZQT12WDNP9YVYBRV3C3
kind: task
title: Реализовать встроенный сохранитель скриншотов отладочной версии Nomatod
priority: 30
parent: STO-01MB8J3MRWX8RZDCK9XR1H6R53
result: |-
    Выполнено, коммит cd1b9c9 (`Add debug screenshots through the engine render pipeline`).

    Файлы: новые `crates/syringa-p/src/graphics/screenshot.rs`; изменены `crates/syringa-p/src/{app.rs,graphics.rs,input.rs}`, `crates/syringa-p/src/graphics/offscreen.rs`, `crates/nomatod/src/{application.rs,game_smoke.rs,main.rs}`, `AGENTS.md`.

    Механизм:
    - Публичный `syringa_p::graphics::SceneScreenshotWriter` с ленивым OffscreenSceneRenderer, последовательными именами `00001-main_menu.png` и безопасными state labels. `OffscreenSceneRenderer::resize` переиспользует device, а `from_device`/`write_scene_with_device` используют клоны handles существующего окна. Это важно: первая версия создавала второй GPU device и вызвала аварийное завершение драйвера; после перехода на общие Device/Queue реальный захват проходит без аварии.
    - `Frame::request_screenshot(state_label)` передаёт запрос через FrameOutput. WindowApplication выполняет offscreen render только после успешного present той же Scene: MSAA resolve, post-process, HUD и активные overlays сохраняются. Размеры соответствуют текущему окну. Ошибки создания/записи выводятся без panic и не останавливают игру; успешный путь печатается.
    - F12 добавлен в Key/winit map. Обработчик игры и smoke-код изъяты из release через `cfg(debug_assertions)`. `--screenshot-dir <dir>` выбирает вывод, default `target/screenshots/`; `--diagnostics` оставляет включённым, `--no-diagnostics` отключает. CLI unknown/missing args не принимаются.
    - `--screenshot-smoke` запрашивает кадр и выходит только после present с реальным запросом (исправлены две ранние edge-ситуации с updates до render). Команда задокументирована: `cargo run -p nomatod -- --screenshot-smoke --screenshot-dir target/screenshots/smoke`.
    - Синхронная PNG-запись может кратко остановить render thread; fixed-tick симуляция не меняется.

    Проверки:
    - PNG unit test использует `offscreen_test_lock`, проверяет сигнатуру, RGBA decode, ненулевые пиксели и resize 320x200 -> 640x400 на том же device.
    - Реальный Windows debug smoke exit 0: `Screenshot saved: target/screenshots/smoke/00001-smoke.png`. PNG прочитан визуально: главное меню Nomatod, корректный фокус и HUD-подсказки, размер 1920x1080 соответствует окну.
    - `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace -- --test-threads=1` зелёные: 538 passed, 0 failed, 1 ignored. `git diff --check`/LF и git status после коммита чистые.
created_at: 2027-01-01T12:03:15.8340745Z
updated_at: 2027-01-01T13:24:09.7844283Z
completed_at: 2027-01-01T13:24:09.7844283Z
reopened_at: null
deleted_at: null
---

Проблема: агент разработки запускает отладочную (debug) сборку интерактивного приложения (`cargo run -p nomatod`), но не имеет простого и очевидного способа в произвольный момент сохранить внешний вид программы — то, что видит пользователь, — в графический файл для анализа результата или сравнения с ожиданием. У редактора есть headless `--ui-snapshot`, у аудиотракта есть записи/спектрограммы, а у живого визуального состояния игры аналога нет.

Требования:
1. Триггер «в произвольный момент»: выделенная клавиша в отладочной сборке (выбрать свободную — проверить отсутствие конфликтов с игровыми биндингами, локализацией подсказок и клавишами движка, заняты F3/F4; кандидат F12). Это инструмент разработчика, а не игровой контент: локализация и геймпад-дублирование не обязательны.
2. CLI-опции для агента: `--screenshot-dir <dir>` (каталог вывода; по умолчанию каталог внутри `target/`, вне git — по аналогии с `target/audio-diagnostics/`, например `target/screenshots/`); по желанию реализующего — авто-снимок по интервалу и/или `--screenshot-on-exit` для неинтерактивных прогонов. Горячая клавиша обязательна.
3. Содержимое снимка: финальный кадр, как его видит пользователь, — после post-process (MSAA resolve, screen-space эффекты), включая активные отладочные оверлеи (diagnostics/audio overlay) и HUD, с корректными размерами окна. Захват из собственного рендера (например, рендер кадра через тот же pipeline в offscreen-цель по образцу `graphics::OffscreenSceneRenderer`, либо readback present-таргета), а не скриншот экрана ОС.
4. Механизм — в syringa-p (публичный, переиспользуемый игрой/тестами/редактором), на существующей базе: `OffscreenSceneRenderer`, crate `png` (0.18.x, лицензия MIT OR Apache-2.0 — уже проверена). Игра (nomatod) только подключает триггер, каталог и клавишу. Захват не влияет на результат симуляции (fixed-tick не зависит от FPS); допустимый кратковременный stall на запись задокументировать, при возможности писать файл вне горячего пути рендера.
5. Включение: по образцу `DiagnosticsConfig` — в debug включено по умолчанию, в release клавиша ничего не делает и overhead нулевой; уважать `--diagnostics`/`--no-diagnostics`.
6. Обратная связь: путь сохранённого файла печатается в консоль/структурированный лог; понятные и различимые имена файлов (состояние/порядковый номер/время); ошибки записи (нет каталога/доступа) не паникуют, а сообщают и продолжают работу.
7. Документация: обновить AGENTS.md (клавиша, флаги, каталог по умолчанию); при необходимости — строку в дизайн-документе про визуальную диагностику отладочной версии.

Критерии готовности:
- В debug-сборке агент нажатием одной клавиши в любой момент (меню, уровень, пауза, поверх оверлеев) получает корректный PNG в предсказуемом каталоге; путь виден в выводе; снимок визуально соответствует видимому кадру, включая post-process и оверлеи.
- Release-сборка ведёт себя как раньше (клавиша неактивна, overhead отсутствует).
- Автотест корректного PNG (сигнатура, размеры, ненулевое содержимое) по образцу существующих PNG-smoke (учесть `offscreen_test_lock` для offscreen wgpu-тестов); реальный smoke на Windows: запуск debug-сборки, нажатие клавиши, проверка появления файла.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` зелёные; результат закоммичен, хеш в result.
