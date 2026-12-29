---
schema: 1
id: DOC-01MB1N7WVZW5PA5YSZT7ZE1R20
title: Архитектура Nomatod и публичный API syringa-p
entity_id: EPI-01MB1KHP2WHB7RNRQPH1KJ1DK7
created_at: 2026-12-29T19:43:08.6716232Z
updated_at: 2026-12-29T19:43:08.6716232Z
deleted_at: null
---

# Архитектура Nomatod и публичный API syringa-p

## 1. Границы и направление зависимостей

Workspace разделён на два пакета:

- `syringa-p` — переиспользуемый движок: цикл приложения, время, окно, ввод, хранилище сущностей и событий, состояния, векторная графика, FM-синтез и аудиовывод.
- `nomatod` — исполняемый пакет игры: правила, операторы, оружие, артефакты, враги, уровни, игровые состояния, привязки действий, контент и локализация.

Разрешена только зависимость `nomatod -> syringa-p`. Движок не импортирует игровые типы, идентификаторы контента и правила Nomatod. Платформенные библиотеки подключает только `syringa-p`; их типы не входят в публичные игровые интерфейсы.

Игровой код разделяется на `content` (данные и валидация), `simulation` (детерминированные правила), `presentation` (команды графики и звука) и `app` (состояния и связывание). Симуляция не обращается к окну, GPU, аудиоустройству, системным часам и локализации.

## 2. Минимальные кроссплатформенные зависимости

- `winit` — окно, цикл событий ОС и клавиатура.
- `wgpu` — GPU-абстракция для Windows, Linux и macOS.
- `bytemuck` — проверяемое представление вершин и uniform-данных в памяти GPU.
- `lyon` — тесселяция векторных контуров; растровые игровые изображения не используются.
- `gilrs` — геймпады; клавиатура остаётся доступной через `winit`.
- `cpal` — аудиовывод; синтез и микширование реализует сам `syringa-p`.
- `pollster` — только блокирующий запуск асинхронной инициализации `wgpu` из `run`.

Конкретные совместимые версии и транзитивные зависимости фиксируются в `Cargo.toml` и `Cargo.lock` задачами соответствующих подсистем. Готовые игровые движки, ECS, синтезаторы и UI-фреймворки не добавляются. Внутренние ошибки библиотеки используют собственные типы и `std::error::Error`.

Платформенный код сосредоточен в приватном модуле `syringa_p::platform`. Наружу выдаются только собственные типы движка. Особенности ОС и backend-ов изолируются в адаптерах окна, графики, геймпада и аудио.

## 3. Публичная структура библиотеки

```rust
pub mod app;
pub mod audio;
pub mod graphics;
pub mod input;
pub mod state;
pub mod time;
pub mod world;
```

Модуль `platform` остаётся приватным. Ниже приведён нормативный контракт API; реализация может добавлять служебные методы, не меняя направления зависимостей и семантики.

### Приложение и время

```rust
pub struct EngineConfig {
    pub fixed_step: Duration,
    pub max_frame_time: Duration,
    pub max_steps_per_frame: u32,
    pub window: WindowConfig,
    pub audio: AudioConfig,
}

pub trait Game {
    fn update(&mut self, context: &mut UpdateContext);
    fn render(&self, interpolation: f32, frame: &mut Frame);
    fn mix_audio(&mut self, queue: &mut AudioQueue);
}

pub fn run<G: Game + 'static>(config: EngineConfig, game: G)
    -> Result<(), EngineError>;

pub struct UpdateContext<'a> {
    pub tick: Tick,
    pub input: &'a InputSnapshot,
    pub events: &'a mut EngineEvents,
}
```

`fixed_step` по умолчанию равен 1/60 секунды. `Tick` — монотонный `u64`; игровая длительность вычисляется как `tick * fixed_step`. `max_frame_time` ограничивает вклад долгой приостановки, а `max_steps_per_frame` предотвращает бесконечное наверстывание. Избыток накопленного времени отбрасывается с диагностическим событием; длительность шага никогда не изменяется.

### Ввод

```rust
pub struct InputSnapshot { /* неизменяемый снимок на тик */ }
pub enum Key { /* платформенно-независимые физические клавиши */ }
pub enum GamepadButton { /* нормализованные кнопки */ }
pub enum GamepadAxis { LeftX, LeftY, RightX, RightY, Triggers }
pub enum ButtonState { Released, Pressed, JustPressed, JustReleased }

impl InputSnapshot {
    pub fn key(&self, key: Key) -> ButtonState;
    pub fn gamepad_button(&self, button: GamepadButton) -> ButtonState;
    pub fn axis(&self, axis: GamepadAxis) -> f32;
}
```

Снимок фиксируется на границе тика. `JustPressed` и `JustReleased` видны ровно один simulation tick. Привязки к действиям вроде `Jump`, `Fire` и `Pause` принадлежат `nomatod`. Геймпад и клавиатура равнозначны; мышь — отдельный необязательный адаптер.

### Сущности и события

```rust
pub struct Entity { /* поколение + индекс */ }
pub struct World { /* компонентные хранилища */ }
pub struct EventQueue<T> { /* очередь с устойчивым порядком */ }

impl World {
    pub fn spawn(&mut self) -> Entity;
    pub fn despawn(&mut self, entity: Entity) -> Result<(), WorldError>;
    pub fn insert<T: 'static>(&mut self, entity: Entity, component: T)
        -> Result<(), WorldError>;
    pub fn get<T: 'static>(&self, entity: Entity) -> Option<&T>;
    pub fn get_mut<T: 'static>(&mut self, entity: Entity) -> Option<&mut T>;
}
```

Поколения предотвращают обращение к удалённой сущности по повторно использованному индексу. Системы игры выполняются в явно заданном порядке. События содержат только owned-данные, обрабатываются в порядке добавления и имеют определённые правила очистки на границе тика. Удаление и добавление сущностей применяется через очередь команд после обхода хранилищ.

### Состояния

```rust
pub enum Transition<S> { None, Push(S), Pop, Replace(S), Clear }

pub trait State {
    fn update(&mut self, context: &mut UpdateContext) -> Transition<Self>
    where Self: Sized;
    fn render(&self, interpolation: f32, frame: &mut Frame);
}

pub struct StateStack<S> { /* переходы на границе тика */ }
```

Переходы применяются после завершения текущего тика в порядке постановки. Игровые состояния `Boot`, `MainMenu`, `OperatorSelect`, `Briefing`, `Playing`, `Paused`, `Results` и `CampaignComplete` определяются в `nomatod`. `Playing` содержит фиксированного выбранного оператора до завершения попытки; `Paused` останавливает симуляцию, но не рендеринг и обработку команд меню.

### Графика

```rust
pub struct Renderer { /* приватный wgpu backend */ }
pub struct Frame { /* команды текущего кадра */ }
pub struct Camera2 { /* мировое преобразование и viewport */ }
pub struct Transform2 { /* положение, поворот, масштаб */ }
pub struct Color { pub r: f32, pub g: f32, pub b: f32, pub a: f32 }
pub struct VectorPath { /* контуры и кривые */ }
pub enum Paint { Fill(Color), Stroke { color: Color, width: f32 } }

impl Frame {
    pub fn clear(&mut self, color: Color);
    pub fn set_camera(&mut self, camera: &Camera2);
    pub fn draw_path(&mut self, path: &VectorPath, paint: Paint, transform: Transform2);
    pub fn draw_text(&mut self, text: &TextRun, transform: Transform2);
}
```

Симуляция выдаёт данные, presentation строит неизменяемые команды кадра. Рендеринг не меняет игровое состояние. Предыдущая и текущая позиции интерполируются коэффициентом `accumulator / fixed_step`. Частицы, тени, фильтры и другие эффекты создаются runtime-командами и шейдерами. Порядок слоёв: фон, карта, сущности, частицы мира, освещение и фильтры, HUD, меню.

### Аудио

```rust
pub struct AudioConfig { pub sample_rate: u32, pub max_voices: u16 }
pub struct AudioQueue { /* заранее выделенные очереди команд */ }
pub struct VoiceHandle { /* поколение + индекс голоса */ }
pub struct FmPatch { /* операторы, алгоритм, огибающие */ }
pub struct FmNote { pub patch: PatchId, pub frequency: f32, pub velocity: f32 }
pub struct EffectSettings { pub delay: DelaySettings, pub reverb: ReverbSettings, pub distortion: DistortionSettings }

impl AudioQueue {
    pub fn start(&mut self, note: FmNote, tick: Tick) -> Option<VoiceHandle>;
    pub fn stop(&mut self, voice: VoiceHandle);
    pub fn set_effects(&mut self, settings: EffectSettings);
}
```

Основной поток только ставит команды в очередь с ограниченной ёмкостью. Audio callback читает команды, выделяет голоса из заранее созданного пула, выполняет FM-синтез, микширование и эффекты. В callback запрещены аллокации, блокировки, файловый ввод-вывод и обращение к игровым правилам. При нехватке голосов применяется детерминированная политика приоритета/кражи голоса. Звук не влияет на симуляцию; `Tick` нужен только для синхронизации команд.

## 4. Поток кадра

1. `winit` передаёт события окна и клавиатуры; адаптер геймпада обновляет нормализованное состояние.
2. Из реального elapsed time пополняется аккумулятор, с учётом `max_frame_time`.
3. Пока аккумулятор содержит полный шаг и не исчерпан `max_steps_per_frame`: зафиксировать ввод, выполнить системы симуляции, распространить события, применить очереди сущностей и переходы состояний, увеличить `Tick`.
4. Построить команды графики с интерполяцией и выполнить `wgpu`-рендеринг.
5. Передать звуковые команды в lock-free/заранее выделенную очередь. Аудиопоток работает независимо и не управляет симуляцией.
6. Повторить обработку событий ОС. Закрытие окна и ошибки неустранимой инициализации завершают `run` через `EngineError`.

Порядок simulation systems Nomatod: ввод/команды -> AI -> движение -> столкновения -> оружие и урон -> артефакты и цели уровня -> события presentation. Рендеринг и звук только наблюдают результаты тика.

## 5. Детерминизм и данные

Симуляция использует фиксированный шаг, стабильный порядок сущностей и событий, собственный seedable RNG и целочисленный `Tick`. FPS, частота аудиоустройства и число эффектов не меняют результат. Вещественные расчёты не используют платформенно-зависимые функции там, где требуется воспроизводимость между ОС; повторяемость проверяется одинаковыми последовательностями ввода.

Операторы, оружие, артефакты, совместимость, враги и уровни задаются данными в `nomatod`. Все ссылки используют стабильные строковые идентификаторы и валидируются при загрузке. Формат кампании не ограничивает число уровней пятью. Локализация обращается к строкам по ключам; английский каталог является исходным, дополнительные языки не требуют изменений логики.

## 6. Контракты независимой реализации и проверки

- `time`: тесты аккумулятора, ограничения кадра и неизменности шага.
- `input`: тесты переходов кнопок и независимых привязок клавиатуры/геймпада; ручной smoke-тест на реальных устройствах.
- `world` и `state`: тесты поколений сущностей, порядка событий и переходов на границе тика.
- `graphics`: headless-совместимое построение команд плюс оконный smoke-тест `wgpu`; никаких игровых типов в API.
- `audio`: offline-рендер FM/эффектов, проверка пределов голосов и отсутствия аллокаций в callback; ручной smoke-тест устройства вывода.
- `app`: сценарий запуск -> меню -> выбор оператора -> уровень -> пауза -> результат с клавиатуры и геймпада.

Для изменений пакетов обязательны `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` и `cargo test --workspace`. Платформенные изменения дополнительно проверяются CI на Windows, Linux и macOS.
