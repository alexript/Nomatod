---
schema: 1
id: SUB-01MB83BQ2V144GGW6BN8VNEHX6
kind: subtask
title: Провести полный регрессион аудиоядра и нативный audio-smoke
priority: 40
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
depends_on:
    - SUB-01MB83BQ2V144GGW6BN598D9PS
created_at: 2027-01-01T07:45:20.4759055Z
updated_at: 2027-01-01T07:45:20.4759055Z
completed_at: null
reopened_at: null
deleted_at: null
---

Финальная приёмка исходной SUB-01MB73ENJC87KTY2SR6Y203CTZ после предыдущих частей. Проверить tick_live редактора и совместимость его ~50% fill pacing с prebuffer threshold; исправить только при реальной регрессии. Прогнать cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace; cargo run -p nomatod --release -- --audio-smoke. Проверить LF во всех изменённых .rs и git status без временных файлов/.tasking/.lock. Убедиться, что выполнены все критерии исходной задачи: atomic queue, prebuffer/rebuffer, no PCM overwrite, stereo pitch, honest metrics, options/fallback, 0 alloc/dealloc, coverage/stutter_sim/editor/game tests. Зафиксировать в result полный список файлов, публичные API/единицы samples vs frames, дефолты и пороги, числа underrun/FFT/alloc, passed counts и audio-smoke. Не закрывать при любой невыполненной проверке.

<!-- tasking-decompose:fingerprint=c0ae01e3c9e0412afe03e091f0345ed1bb1846193f524758a8586b732c2ca9cb:index=3 -->
