---
schema: 1
id: SUB-01MB88JHWEEEGM97N61V57K1WT
kind: subtask
title: Обновить after-fix audio-stutter smoke и провести нативную приёмку
priority: 40
parent: TSK-01MB5QXZSD6ANCB2JPRKAHB0B6
depends_on:
    - SUB-01MB88JHWEEEGM97N61QNTT5SG
created_at: 2027-01-01T09:16:27.406859Z
updated_at: 2027-01-01T09:16:27.406859Z
completed_at: null
reopened_at: null
deleted_at: null
---

Финальная часть исходной SUB-01MB73ENJC87KTY2SR717601NG. Обновить `audio_stutter_smoke.rs`/диагностику: историческая before-модель сохраняется, новый smoke использует реальный production ApplicationAudio/pump, пишет только `target/audio-diagnostics/stutter-after/`, измеряет native PCM underrun на штатной петле и stops 40–100 ms с целью/проверкой 0, проверяет native SFX pitch ~440 Hz, сохраняет WAV/SVG/PNG и `stutter_after_metrics.json` со сравнением before/after и release mean/p99 callback budget для 8 voices+effects (<50%). Не затирать stutter-before. Обновить AGENTS.md про game watermark и after-path. Прогнать последовательно, CARGO_BUILD_JOBS<=2 и без параллельных процессов: fmt; clippy workspace -D warnings; cargo test --workspace; release --audio-smoke, --audio-stutter-smoke, --game-smoke; editor --scenario-smoke и --window-smoke если доступно. Прочитать минимум два after PNG через Read и проверить отсутствие dropout-полос. Проверить LF/git status. В result полные параметры, CPU scenarios/diff/dropped_lag, native device buffer requested/factual, pitch, underrun, performance mean/p99, alloc/dealloc, paths, обновлённые старые tests и passed counts. Не закрывать при невыполненных проверках.

<!-- tasking-decompose:fingerprint=3da1ecf874d4de1e14960c059aa47513f14946eb9dad97b08357a959a59d773e:index=3 -->
