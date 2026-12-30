---
schema: 1
id: SUB-01MB3AKXE9TCQKGS3YHETA0QJN
kind: subtask
title: Создать векторное исполнение Relay Warden
priority: 30
parent: TSK-01MB1KV8QY6R6KP514TNC91HKA
result: 'Векторное исполнение Relay Warden реализовано: процедурный renderer отображает три фазы, рывок, радиальные атаки и окно уязвимости. Два geometry-теста и общие проверки пройдены: cargo fmt --all -- --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace (277 тестов); --enemy-smoke; --vector-smoke. Коммит aa7bda3 feat: render optional boss phases.'
created_at: 2026-12-30T11:15:57.0018052Z
updated_at: 2026-12-30T11:28:49.5247432Z
completed_at: 2026-12-30T11:28:49.5247432Z
reopened_at: null
deleted_at: null
---

Добавить уникальный векторный силуэт босса и процедурные анимации фаз, dash, радиальные области, быстрые залпы и уязвимое окно без растров. Проверить различия фаз и тесселляцию состояний в двух разрешениях.

<!-- tasking-decompose:fingerprint=fc170c38ae7620c0b038cc4c0fd601f329c6d81513b700908ca2588224d8dba9:index=1 -->
