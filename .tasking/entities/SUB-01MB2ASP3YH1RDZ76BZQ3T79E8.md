---
schema: 1
id: SUB-01MB2ASP3YH1RDZ76BZQ3T79E8
kind: subtask
title: Создать каталог FM-звуков и диспетчер голосов
priority: 20
parent: TSK-01MB1KYBWFBTZVYQVYFA9VQ54A
result: 'Создан `nomatod::audio_sfx` с 19 generator-defined звуками: Footstep/Land/Jump, шесть атак операторов, Hit, Explosion, Pickup, Equip, Death, Boss, Evacuation и три UI-сигнала. Каждый `GameSound` задаёт FM patch, one-shot ADSR, частоту, velocity, duration/cooldown, priority и диапазоны вариативности. `SfxDirector` имеет фиксированный max_voices, deterministic xorshift pitch/velocity variation, cooldown suppression, priority/age stealing, истечение и stop_all; команды применяются к `FmSynth` с конкретным `FmNoteId`. Тесты подтверждают finite non-silent вывод всех звуков, попарную различимость шести атак, повторяемую вариативность, неизменный UI pitch, лимит полифонии и release истёкших голосов. Пройдены fmt, Clippy `-D warnings` и 214 тестов. Коммит: `594de93 feat: add FM game sound director`.'
created_at: 2026-12-30T01:59:51.6783604Z
updated_at: 2026-12-30T02:03:00.317929Z
completed_at: 2026-12-30T02:03:00.317929Z
reopened_at: null
deleted_at: null
---

Описать инструкциями генератора движение, прыжок, атаки шести операторов, hit, explosion, pickup, equip, death, boss, evacuation и UI. Добавить one-shot ADSR, deterministic pitch/velocity variation, cooldown, приоритеты и фиксированный лимит голосов с steal/suppress. Офлайн-тесты должны подтверждать различимость, вариативность и ограничение полифонии.

<!-- tasking-decompose:fingerprint=c49483bd19b94f11c1df4b7bee4d20de512f4b70c18f50884225607b51677027:index=0 -->
