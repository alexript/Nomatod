---
schema: 1
id: SUB-01MB9SMCK4R6RKXB30RGQ2CJZA
kind: subtask
title: Применить и измерить безопасное ускорение сборки
priority: 20
parent: TSK-01MB8WZZQ3AHAKEBF5E1DVFX1P
depends_on:
    - SUB-01MB9SM0ZK41FAC5RDZEZFFHKD
result: 'Выполнено коммитом b827f8e. Применено только [profile.dev] debug="line-tables-only"; opt-level 2/1 и release не изменены. Одна и та же методика jobs=2: cold 987.458→834.170s (−15.52%); incremental syringa-p 73.527→47.555s (−35.32%), nomatod 71.329→44.239s (−37.98%), editor 36.818→21.708s (−41.04%); check 17.549→14.337s (−18.30%); clippy 39.012→38.873s (−0.36%, значимого эффекта нет); test 569.250→467.163s (−17.93%). Все exit 0. Первый after/ сохранён как cache-format transition, корректное сравнение в after-steady/. Сводка target/build-diagnostics/comparison.json, HTML/logs во before/after/after-steady. Linker/dependency pruning не применены: основная остаточная стоимость codegen и test runtime, побочный linker не был узким местом, требующим риска конфигурации. AGENTS содержит раздел Сборка и ускорение и ресурсные правила. После изменения прошли настоящий --font-acceptance-smoke (6 game PNG) и editor --ui-snapshot (8 PNG), кадр визуально проверен.'
created_at: 2027-01-01T23:33:47.7485114Z
updated_at: 2027-01-02T01:09:07.6191612Z
completed_at: 2027-01-02T01:09:07.6191612Z
reopened_at: null
deleted_at: null
---

Вторая часть после baseline. По отчётам выбрать минимальные меры: dev debug info, codegen/linker, jobs/optional cache без обязательной внешней установки. Зафиксировать config/Cargo profiles/AGENTS, повторить одной методикой after и записать выигрыш по cold/incremental/check/clippy/test. Отклонить неэффективное числами. Не менять release и resource-e2e target isolation. Зелёные стандартные проверки и реальные game/editor smoke. Коммит.
