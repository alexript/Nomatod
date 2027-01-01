---
schema: 1
id: TSK-01MB8KYWTABWQYEKCEQ202Y8F7
kind: task
title: Переработать HUD, меню, выбор оператора, арсенал и результаты
priority: 2067
parent: STO-01MB8KPRZTWPGQBHZZXY53P3RE
depends_on:
    - TSK-01MB8KR8S4AVBPX6R7JMAJZG86
    - TSK-01MB8KT883T46CYF0WCEC5STJ1
    - TSK-01MB8KVJ4TJ9KDYAMET080V1KS
    - TSK-01MB8KX7H0ESMD538QGDF45SN9
created_at: 2027-01-01T12:35:26.154787Z
updated_at: 2027-01-01T12:38:30.8275307Z
completed_at: null
reopened_at: null
deleted_at: null
---

Применить фирменные открытые скобы/парные швы к `hud_visual.rs`, `menu_visual.rs`, `campaign_screens_visual.rs`, `arsenal_visual.rs` и `results_visual.rs`; обновить векторные панели, сегменты HP/энергии, focus и prompts. Портреты операторов и экипировка рендерятся живыми ресурсными моделями, иконки/шрифт — векторные. Готово полное прохождение меню→выбор→briefing→игра→pause→результаты клавиатурой и геймпадом, проверка safe area/контраста/localization/hot-plug и style frames всех экранов.
