---
schema: 1
id: SUB-01MB3QKN7SDEDT0QFPMV50H6FW
kind: subtask
title: Задокументировать графические и аудио API syringa-p
priority: 30
parent: TSK-01MB1M1D5YA16HWVERZSNSJ84P
result: 'Добавлено 223 строки rustdoc для wgpu Renderer, Color/RenderOutcome/GraphicsError, VectorPath/Scene/tessellation, FM ADSR/operator/patch/voice, FmSynth, Score/Track, Sequencer и AudioOutput. Добавлены исполняемые примеры vector scene и FM generation. Поведение не изменено. Проверки: RUSTDOCFLAGS="-D warnings" cargo doc -p syringa-p --no-deps; cargo test -p syringa-p --doc (4 passed); cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (309 unit + 4 doc passed). Коммит 7ec970d docs: define syringa-p graphics and audio APIs.'
created_at: 2026-12-30T15:03:00.0895676Z
updated_at: 2026-12-30T15:27:16.9113864Z
completed_at: 2026-12-30T15:27:16.9113864Z
reopened_at: null
deleted_at: null
---

Задокументировать wgpu renderer, vector graphics и audio/FM, назначение модулей, основные публичные типы и методы без изменения поведения. Проверить rustdoc, примеры API и unit-тесты, зафиксировать результат коммитом.

<!-- tasking-decompose:fingerprint=cbe4c75a42e5391c143fe1f864def14068c4329a914789f484f25d67e60b11df:index=1 -->
