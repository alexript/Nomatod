---
schema: 1
id: SUB-01MB88JHWEEEGM97N61NAECMCT
kind: subtask
title: Устранить двойной SFX trigger и двойной SfxDirector tick
priority: 40
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
depends_on:
    - SUB-01MB88JHWEEEGM97N61MBVNK64
created_at: 2027-01-01T09:16:27.406859Z
updated_at: 2027-01-01T09:16:27.406859Z
completed_at: null
reopened_at: null
deleted_at: null
---

Часть исходной SUB-01MB73ENJC87KTY2SR717601NG. Изучить `feedback.rs` и `audio_sfx.rs`. Добавить явный external native SFX mode в GameFeedback (default false сохраняет offline behavior). Для каждого gameplay event выбирать тот же звук, что старый `handle_event` (включая role-specific attack_sound для ShotFired), запускать ровно один раз через AudioOutput с cooldown, не запускать второй event_sound и не трогать внутренний synth. События без старого internal sound, но со старым event_sound, должны давать ровно один внешний звук. В native external mode один `SfxDirector::tick()` на игровой шаг: никакого внутреннего tick_with_synth перед tick_output; stopped ids доходят до output.stop_fm. Offline/Silent сохраняют прежний путь. Добавить CPU-only tests на ровно один trigger, отсутствие внутренних SFX voices, expiry ровно на D-м tick и menu_sfx_expire_instead_of_humming. Не открывать устройство в новых тестах. Проверки: cargo fmt; cargo test -p nomatod --lib; cargo test --workspace при необходимости совместимости. Зафиксировать mapping и изменённые тесты.

<!-- tasking-decompose:fingerprint=3da1ecf874d4de1e14960c059aa47513f14946eb9dad97b08357a959a59d773e:index=1 -->
