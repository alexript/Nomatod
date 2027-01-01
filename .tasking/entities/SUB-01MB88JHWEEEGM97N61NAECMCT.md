---
schema: 1
id: SUB-01MB88JHWEEEGM97N61NAECMCT
kind: subtask
title: Устранить двойной SFX trigger и двойной SfxDirector tick
priority: 40
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
depends_on:
    - SUB-01MB88JHWEEEGM97N61MBVNK64
result: |-
    Выполнено, коммит 9cbeaf0 (`Unify native SFX triggering and expiry ticks`). Файлы: `crates/nomatod/src/{application.rs,application_audio.rs,audio_sfx.rs,feedback.rs}`.

    `GameFeedback` имеет `external_sfx_output=false` по умолчанию и публичный setter; ApplicationAudio включает режим только для Native. `handle_event` теперь возвращает `Result<GameSound, MusicDirectorError>`: выбор остаётся прежним для всех веток (ShotFired/SpecialUsed -> `attack_sound(self.role)`, Pickup/Equip/Boss/Hit/Explosion/Death/UiCancel/Evacuation и boss defeat по прежним правилам), частицы/анимация/music cues не изменены. External mode не запускает внутренний synth; ApplicationAudio вызывает `play_sound` ровно один раз с возвращённым звуком и больше не добавляет `event_sound` вторым разным голосом. Offline/Silent сохраняют внутренний trigger; исторический diagnostic mirror продолжает использовать старый `event_sound` для before-анализа.

    `GameFeedback::step` в external mode не вызывает `tick_with_synth`; ApplicationAudio выполняет только `tick_output`, то есть один `SfxDirector::tick()` на игровой тик и своевременный `stop_fm`. Для CPU-only проверки добавлен публичный `SfxOutput` с двумя существующими операциями start/stop и impl для AudioOutput; `trigger_with_output`, `tick_with_output`, `apply_to_output` и GameFeedback wrappers обобщены по этому trait без новых зависимостей.

    Новый `feedback::external_sfx_event_runs_once_and_expires_after_exact_duration` использует RecordingSfxOutput без устройства: role-specific sound, ровно 1 start/trigger, 0 внутренних SFX voices, 0 expired до D-1 тиков, ровно 1 expired на D-м тике, stopped IDs равны started IDs. Существующий `application::gameplay_events_produce_finite_audio_and_pause_resume` усилен: один выстрел увеличивает `sfx_stats().triggered` ровно на 1. `menu_sfx_expire_instead_of_humming` и все прежние offline feedback/audio_sfx tests проходят.

    Проверки: fmt OK; `cargo clippy -p nomatod --all-targets -- -D warnings` OK; `cargo test -p nomatod --lib -- --test-threads=1` 248 passed; `cargo test --workspace -- --test-threads=1` exit 0, 533 passed, 0 failed, 1 ignored. `git diff --check`, LF 4 файлов и git status после коммита чистые.
created_at: 2027-01-01T09:16:27.406859Z
updated_at: 2027-01-01T09:57:15.738515Z
completed_at: 2027-01-01T09:57:15.738515Z
reopened_at: null
deleted_at: null
---

Часть исходной SUB-01MB73ENJC87KTY2SR717601NG. Изучить `feedback.rs` и `audio_sfx.rs`. Добавить явный external native SFX mode в GameFeedback (default false сохраняет offline behavior). Для каждого gameplay event выбирать тот же звук, что старый `handle_event` (включая role-specific attack_sound для ShotFired), запускать ровно один раз через AudioOutput с cooldown, не запускать второй event_sound и не трогать внутренний synth. События без старого internal sound, но со старым event_sound, должны давать ровно один внешний звук. В native external mode один `SfxDirector::tick()` на игровой шаг: никакого внутреннего tick_with_synth перед tick_output; stopped ids доходят до output.stop_fm. Offline/Silent сохраняют прежний путь. Добавить CPU-only tests на ровно один trigger, отсутствие внутренних SFX voices, expiry ровно на D-м tick и menu_sfx_expire_instead_of_humming. Не открывать устройство в новых тестах. Проверки: cargo fmt; cargo test -p nomatod --lib; cargo test --workspace при необходимости совместимости. Зафиксировать mapping и изменённые тесты.

<!-- tasking-decompose:fingerprint=3da1ecf874d4de1e14960c059aa47513f14946eb9dad97b08357a959a59d773e:index=1 -->
