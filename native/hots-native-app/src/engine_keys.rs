//! The hero's keys as the game has them: its names of the commands and their keys at first (gamehotkeys.txt), its groups
//! (gameuidata.xml, HotkeyInfoArray), its words for the keys (the table in the program: `None Shift Control Alt 1 ...`) and its files:
//! a preset is a .StormHotkeys of the game, so what was set up there works here, and the other way round. What of a file the client has no
//! use for (the voice chat, the observer's keys) stays in it.

use crate::egui::{self, Event, Key, PointerButton, RichText, Vec2};
use crate::ui::kit;
use crate::NativeApp;
use egui_phosphor::regular as icons;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock};

/// What a command does here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// The button of the hero's card in this slot; its way to be cast is the one that is set.
    Slot(&'static str),
    /// The same at once where the pointer is, when the key is let go, and at the hero itself.
    Quick(&'static str),
    OnUp(&'static str),
    Own(&'static str),
    /// The talent in this column of the lowest tier that waits for a choice.
    Talent(u8),
    Talents,
    /// As long as it is held: the quick choice.
    QuickTalents,
    /// The game's own panels and signs: nothing of the hero's card (engine_play.rs and engine_hero.rs ask for them by name).
    Table,
    Follow,
    Center,
    /// The player's group of units of this number. While he has none, its key does what else it does.
    Group(u8),
    /// Held in the views of the third and the first person.
    Walk,
    Jump,
}
struct Entry {
    name: &'static str,
    title: &'static str,
    keys: &'static str,
    group: usize,
    act: Act,
}
const GROUPS: [(&str, &str); 10] = [
    ("Способности", "Кнопки героя. Способ применения берётся из режима выше"),
    ("Управление героем", ""),
    ("Быстрый выбор талантов", "Пока клавиша удерживается, над панелью героя видны таланты, которые можно взять"),
    ("Быстрое применение", "Сразу туда, где курсор, какой бы режим ни был выбран"),
    ("Применение при отпускании", "Нажатие показывает прицел, отпускание применяет"),
    ("Применение на себя", ""),
    ("Вид от первого и третьего лица", "Пока герой ведётся от первого или третьего лица, эти клавиши важнее остальных. Способности, чья клавиша занята движением, стоят здесь на запасных"),
    ("Сигналы союзникам", "Ставятся на землю, на бойца под курсором или на мини-карту. Если не отпускать кнопку, откроется колесо сигналов"),
    ("Камера", "Клавиши положений: сначала создать, потом возвращаться. Пока положение №1 не создано, F5 меняет вид на третье и первое лицо"),
    ("Группы", "Герой из нескольких бойцов: Потерянные Викинги, Самуро. Второе нажатие подряд ведёт к группе камеру. Пока групп нет, эти клавиши применяют активные таланты"),
];
/// The group that only counts while the hero is led from behind or out of his eyes, and counts more than the others then.
const PERSON: usize = 6;
const fn e(name: &'static str, title: &'static str, keys: &'static str, group: usize, act: Act) -> Entry {
    Entry { name, title, keys, group, act }
}
const ENTRIES: [Entry; 125] = [
    e("CommandButton00", "Способность 1", "Q", 0, Act::Slot("Ability1")),
    e("CommandButton01", "Способность 2", "W", 0, Act::Slot("Ability2")),
    e("CommandButton02", "Способность 3", "E", 0, Act::Slot("Ability3")),
    e("CommandButton03", "Героическая способность", "R", 0, Act::Slot("Heroic")),
    e("CommandButton05", "Особенность героя", "D", 0, Act::Slot("Trait")),
    e("CommandButton04", "Транспорт", "Z", 0, Act::Slot("Mount")),
    e("InventoryButtonUse0", "Активный талант 1", "1", 0, Act::Slot("Active1")),
    e("InventoryButtonUse1", "Активный талант 2", "2", 0, Act::Slot("Active2")),
    e("InventoryButtonUse2", "Активный талант 3", "3", 0, Act::Slot("Active3")),
    e("InventoryButtonUse3", "Активный талант 4", "4", 0, Act::Slot("Active4")),
    e("InventoryButtonUse4", "Активный талант 5", "5", 0, Act::Slot("Active5")),
    e("InventoryButtonUse5", "Активный талант 6", "6", 0, Act::Slot("Active6")),
    e("CommandButton10", "Атака", "A", 1, Act::Slot("Attack")),
    e("CommandButton11", "Остановиться", "S", 1, Act::Slot("Stop")),
    e("CommandButton12", "Удерживать позицию", "H", 1, Act::Slot("Hold")),
    e("CommandButton20", "Только движение", "", 1, Act::Slot("ForceMove")),
    e("CommandButton13", "Возвращение на базу", "B", 1, Act::Slot("Hearth")),
    e("CommandButton15", "Способность поля боя", "F", 1, Act::Slot("MapMechanic")),
    e("CommandButton06", "Провокация", "J", 1, Act::Slot("Taunt")),
    e("CommandButton08", "Танец", "Y", 1, Act::Slot("Dance")),
    e("CommandButton17", "Граффити", "T", 1, Act::Slot("Spray")),
    e("CommandButton19", "Реплика", "I", 1, Act::Slot("Voice")),
    e("HeroTalentTreeSelection", "Окно талантов", "N", 1, Act::Talents),
    e("HeroLeaderPanel", "Таблица матча", "Tab", 1, Act::Table),
    e("QuickHeroLeaderPanel", "Таблица матча (удерживать)", "F1", 1, Act::Table),
    e("QuickHeroTalentPanel", "Таланты всех героев (удерживать)", "F2", 1, Act::Table),
    e("QuickHeroDeathRecapPanel", "Отчёт о гибели (удерживать)", "F3", 1, Act::Table),
    e("CurrentSelectionInfoPanel", "Сведения о выбранной цели", "C", 1, Act::Table),
    e("EmoteMenu", "Колесо эмоций (удерживать)", "X", 1, Act::Table),
    e("MinimapPing", "Сигнал: выбрать место", "G", 7, Act::Table),
    e("QuickPing", "Сигнал под курсором", "Alt+LeftMouseButton", 7, Act::Table),
    e("PingSelection0", "Опасность", "Control+Alt+NumPad8", 7, Act::Table),
    e("PingSelection1", "Уже иду", "Control+Alt+NumPad6", 7, Act::Table),
    e("PingSelection2", "Нужна помощь", "Control+Alt+NumPad2", 7, Act::Table),
    e("PingSelection3", "Защищать", "Control+Alt+NumPad4", 7, Act::Table),
    e("PingSelection5", "Отступаем", "V", 7, Act::Table),
    e("QuickHeroTalentTreeSelection", "Показать выбор (удерживать)", "Control", 2, Act::QuickTalents),
    e("QuickHeroTalentTreeSelection0", "Талант 1", "Control+1,Control+NumPad1", 2, Act::Talent(1)),
    e("QuickHeroTalentTreeSelection1", "Талант 2", "Control+2,Control+NumPad2", 2, Act::Talent(2)),
    e("QuickHeroTalentTreeSelection2", "Талант 3", "Control+3,Control+NumPad3", 2, Act::Talent(3)),
    e("QuickHeroTalentTreeSelection3", "Талант 4", "Control+4,Control+NumPad4", 2, Act::Talent(4)),
    e("QuickHeroTalentTreeSelection4", "Талант 5", "Control+5,Control+NumPad5", 2, Act::Talent(5)),
    e("QuickHeroTalentTreeSelectionFavorite", "Талант из своей сборки в игре", "Control+Grave,Control+NumPad0", 2, Act::Table),
    e("CommandButtonQuickCast00", "Способность 1", "", 3, Act::Quick("Ability1")),
    e("CommandButtonQuickCast01", "Способность 2", "", 3, Act::Quick("Ability2")),
    e("CommandButtonQuickCast02", "Способность 3", "", 3, Act::Quick("Ability3")),
    e("CommandButtonQuickCast03", "Героическая способность", "", 3, Act::Quick("Heroic")),
    e("CommandButtonQuickCast05", "Особенность героя", "", 3, Act::Quick("Trait")),
    e("CommandButtonQuickCast04", "Транспорт", "", 3, Act::Quick("Mount")),
    e("CommandButtonQuickCast10", "Атака", "", 3, Act::Quick("Attack")),
    e("CommandButtonQuickCast20", "Только движение", "", 3, Act::Quick("ForceMove")),
    e("InventoryButtonQuickCast0", "Активный талант 1", "", 3, Act::Quick("Active1")),
    e("InventoryButtonQuickCast1", "Активный талант 2", "", 3, Act::Quick("Active2")),
    e("InventoryButtonQuickCast2", "Активный талант 3", "", 3, Act::Quick("Active3")),
    e("InventoryButtonQuickCast3", "Активный талант 4", "", 3, Act::Quick("Active4")),
    e("InventoryButtonQuickCast4", "Активный талант 5", "", 3, Act::Quick("Active5")),
    e("InventoryButtonQuickCast5", "Активный талант 6", "", 3, Act::Quick("Active6")),
    e("CommandButtonQuickCastOnUp00", "Способность 1", "", 4, Act::OnUp("Ability1")),
    e("CommandButtonQuickCastOnUp01", "Способность 2", "", 4, Act::OnUp("Ability2")),
    e("CommandButtonQuickCastOnUp02", "Способность 3", "", 4, Act::OnUp("Ability3")),
    e("CommandButtonQuickCastOnUp03", "Героическая способность", "", 4, Act::OnUp("Heroic")),
    e("CommandButtonQuickCastOnUp05", "Особенность героя", "", 4, Act::OnUp("Trait")),
    e("CommandButtonQuickCastOnUp04", "Транспорт", "", 4, Act::OnUp("Mount")),
    e("CommandButtonQuickCastOnUp10", "Атака", "", 4, Act::OnUp("Attack")),
    e("CommandButtonQuickCastOnUp20", "Только движение", "", 4, Act::OnUp("ForceMove")),
    e("InventoryButtonQuickCastOnUp0", "Активный талант 1", "", 4, Act::OnUp("Active1")),
    e("InventoryButtonQuickCastOnUp1", "Активный талант 2", "", 4, Act::OnUp("Active2")),
    e("InventoryButtonQuickCastOnUp2", "Активный талант 3", "", 4, Act::OnUp("Active3")),
    e("InventoryButtonQuickCastOnUp3", "Активный талант 4", "", 4, Act::OnUp("Active4")),
    e("InventoryButtonQuickCastOnUp4", "Активный талант 5", "", 4, Act::OnUp("Active5")),
    e("InventoryButtonQuickCastOnUp5", "Активный талант 6", "", 4, Act::OnUp("Active6")),
    e("CommandButtonSelf00", "Способность 1", "Alt+Q", 5, Act::Own("Ability1")),
    e("CommandButtonSelf01", "Способность 2", "Alt+W", 5, Act::Own("Ability2")),
    e("CommandButtonSelf02", "Способность 3", "Alt+E", 5, Act::Own("Ability3")),
    e("CommandButtonSelf03", "Героическая способность", "Alt+R", 5, Act::Own("Heroic")),
    e("CommandButtonSelf05", "Особенность героя", "Alt+D", 5, Act::Own("Trait")),
    e("InventoryButtonUseSelf0", "Активный талант 1", "Alt+1", 5, Act::Own("Active1")),
    e("InventoryButtonUseSelf1", "Активный талант 2", "Alt+2", 5, Act::Own("Active2")),
    e("InventoryButtonUseSelf2", "Активный талант 3", "Alt+3", 5, Act::Own("Active3")),
    e("InventoryButtonUseSelf3", "Активный талант 4", "Alt+4", 5, Act::Own("Active4")),
    e("InventoryButtonUseSelf4", "Активный талант 5", "Alt+5", 5, Act::Own("Active5")),
    e("InventoryButtonUseSelf5", "Активный талант 6", "Alt+6", 5, Act::Own("Active6")),
    e("CameraFollow", "Камера идёт за героем", "L", 8, Act::Follow),
    e("CameraCenter", "Центрировать камеру на герое", "Space", 8, Act::Center),
    e("CameraMoveUp", "Прокрутка вверх", "Up", 8, Act::Table),
    e("CameraMoveDown", "Прокрутка вниз", "Down", 8, Act::Table),
    e("CameraMoveLeft", "Прокрутка влево", "Left", 8, Act::Table),
    e("CameraMoveRight", "Прокрутка вправо", "Right", 8, Act::Table),
    e("CameraZoomNext", "Увеличить", "PageDown", 8, Act::Table),
    e("CameraZoomPrev", "Уменьшить", "PageUp", 8, Act::Table),
    e("CameraZoomLast", "Масштаб: ближе всего и обратно", "End", 8, Act::Table),
    e("CameraZoomFirst", "Камера по умолчанию", "Home", 8, Act::Table),
    e("CameraPush", "Перетаскивание карты мышью", "MiddleMouseButton", 8, Act::Table),
    e("CameraSave0", "Создать положение №1", "Control+F5", 8, Act::Table),
    e("CameraSave1", "Создать положение №2", "Control+F6", 8, Act::Table),
    e("CameraSave2", "Создать положение №3", "Control+F7", 8, Act::Table),
    e("CameraSave3", "Создать положение №4", "Control+F8", 8, Act::Table),
    e("CameraSave4", "Создать положение №5", "Control+Shift+F5", 8, Act::Table),
    e("CameraSave5", "Создать положение №6", "Control+Shift+F6", 8, Act::Table),
    e("CameraSave6", "Создать положение №7", "Control+Shift+F7", 8, Act::Table),
    e("CameraSave7", "Создать положение №8", "Control+Shift+F8", 8, Act::Table),
    e("CameraView0", "Переход к положению №1", "F5", 8, Act::Table),
    e("CameraView1", "Переход к положению №2", "F6", 8, Act::Table),
    e("CameraView2", "Переход к положению №3", "F7", 8, Act::Table),
    e("CameraView3", "Переход к положению №4", "F8", 8, Act::Table),
    e("CameraView4", "Переход к положению №5", "Shift+F5", 8, Act::Table),
    e("CameraView5", "Переход к положению №6", "Shift+F6", 8, Act::Table),
    e("CameraView6", "Переход к положению №7", "Shift+F7", 8, Act::Table),
    e("CameraView7", "Переход к положению №8", "Shift+F8", 8, Act::Table),
    e(TERRAIN, "Рельеф на мини-карте", "", 8, Act::Table),
    e("ControlGroupRecall1", "Выбрать группу №1", "1", 9, Act::Group(1)),
    e("ControlGroupRecall2", "Выбрать группу №2", "2", 9, Act::Group(2)),
    e("ControlGroupRecall3", "Выбрать группу №3", "3", 9, Act::Group(3)),
    e("ControlGroupRecall4", "Выбрать группу №4", "4", 9, Act::Group(4)),
    e("ControlGroupRecall5", "Выбрать группу №5", "5", 9, Act::Group(5)),
    // the client's own, under names the game has not
    e("TankFieldForward", "Вперёд", "W", PERSON, Act::Walk),
    e("TankFieldLeft", "Влево", "A", PERSON, Act::Walk),
    e("TankFieldBack", "Назад", "S", PERSON, Act::Walk),
    e("TankFieldRight", "Вправо", "D", PERSON, Act::Walk),
    e("TankFieldJump", "Прыжок", "Space", PERSON, Act::Jump),
    e("TankFieldRun", "Ускорение (удерживать)", "Shift", PERSON, Act::Walk),
    e("TankFieldButton01", "Способность 2", "C", PERSON, Act::Slot("Ability2")),
    e("TankFieldButton05", "Особенность героя", "V", PERSON, Act::Slot("Trait")),
    e("TankFieldPause", "Пауза движка", "P", 1, Act::Slot("")),
    e("TankFieldCancel", "Отмена прицела", "Escape", 1, Act::Slot("")),
];
/// What the buttons of the mouse do (the same file): not among the commands, for there one key belongs to several, each at its time.
const BUTTONS: [(&str, &str); 6] = [
    (SELECT, "LeftMouseButton"), (GO, "RightMouseButton"), (AIM, "LeftMouseButton"), (AIM_OVER, "RightMouseButton"),
    (MAP, "LeftMouseButton,MiddleMouseButton"), (MAP_AIMING, "RightMouseButton,MiddleMouseButton"),
];
pub const SELECT: &str = "Selection";
pub const GO: &str = "SmartCommand";
pub const AIM: &str = "TargetChoose";
pub const AIM_OVER: &str = "TargetCancel";
/// They lead the camera over the small map: the first when nothing is aimed, the other when something is (0x7e72d0).
pub const MAP: &str = "MinimapNormalView";
pub const MAP_AIMING: &str = "MinimapTargetingView";
/// The game's own lines for a mouse in the left hand: `Selection_LFT`, `SmartCommand_LFT`.
const LEFT_HAND: [(&str, &str); 2] = [(SELECT, "RightMouseButton"), (GO, "LeftMouseButton")];
pub const TERRAIN: &str = "MinimapTerrain";
pub const PAUSE: &str = "TankFieldPause";
pub const WAYS: [&str; 4] = ["TankFieldForward", "TankFieldLeft", "TankFieldBack", "TankFieldRight"];
pub const RUN: &str = "TankFieldRun";
pub const CANCEL: &str = "TankFieldCancel";

// ---- keys

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Base {
    /// The modifiers alone.
    None,
    Key(Key),
    Mouse(PointerButton),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Combo {
    held: [bool; 3], // Control, Alt, Shift
    base: Base,
}
const MODIFIERS: [&str; 3] = ["Control", "Alt", "Shift"];
/// The game's words and egui's keys. egui has no names for the numeric pad's: numpad.rs tells them under names no keyboard has.
const WORDS: [(&str, Key); 101] = {
    use Key::*;
    [
        ("0", Num0), ("1", Num1), ("2", Num2), ("3", Num3), ("4", Num4), ("5", Num5), ("6", Num6), ("7", Num7), ("8", Num8), ("9", Num9),
        ("A", A), ("B", B), ("C", C), ("D", D), ("E", E), ("F", F), ("G", G), ("H", H), ("I", I), ("J", J), ("K", K), ("L", L), ("M", M),
        ("N", N), ("O", O), ("P", P), ("Q", Q), ("R", R), ("S", S), ("T", T), ("U", U), ("V", V), ("W", W), ("X", X), ("Y", Y), ("Z", Z),
        ("Space", Space), ("Grave", Backtick), ("Equals", Equals), ("Minus", Minus), ("BracketOpen", OpenBracket),
        ("BracketClose", CloseBracket), ("BackSlash", Backslash), ("SemiColon", Semicolon), ("Apostrophe", Quote), ("Comma", Comma),
        ("Period", Period), ("Slash", Slash), ("Escape", Escape), ("Enter", Enter), ("Backspace", Backspace), ("Tab", Tab),
        ("Left", ArrowLeft), ("Up", ArrowUp), ("Right", ArrowRight), ("Down", ArrowDown), ("Insert", Insert), ("Delete", Delete),
        ("Home", Home), ("End", End), ("PageUp", PageUp), ("PageDown", PageDown),
        ("F1", F1), ("F2", F2), ("F3", F3), ("F4", F4), ("F5", F5), ("F6", F6), ("F7", F7), ("F8", F8), ("F9", F9), ("F10", F10),
        ("F11", F11), ("F12", F12), ("F13", F13), ("F14", F14), ("F15", F15), ("F16", F16), ("F17", F17), ("F18", F18), ("F19", F19),
        ("F20", F20), ("F21", F21), ("F22", F22), ("F23", F23), ("F24", F24),
        ("NumPad0", PAD[0].1), ("NumPad1", PAD[1].1), ("NumPad2", PAD[2].1), ("NumPad3", PAD[3].1), ("NumPad4", PAD[4].1), ("NumPad5", PAD[5].1),
        ("NumPad6", PAD[6].1), ("NumPad7", PAD[7].1), ("NumPad8", PAD[8].1), ("NumPad9", PAD[9].1), ("NumPadMultiply", PAD[10].1),
        ("NumPadPlus", PAD[11].1), ("NumPadMinus", PAD[12].1), ("NumPadDecimal", PAD[13].1), ("NumPadDivide", PAD[14].1),
    ]
};
/// The numeric pad's keys: Windows' numbers for them, their names here and what stands on them, which the game writes as `Ц 4` (Key/NumPad4/Short).
/// Its Enter is the other one's for the game too.
pub const PAD: [(u16, Key, &str); 15] = {
    use Key::*;
    [
        (0x60, F25, "0"), (0x61, F26, "1"), (0x62, F27, "2"), (0x63, F28, "3"), (0x64, F29, "4"), (0x65, F30, "5"), (0x66, F31, "6"), (0x67, F32, "7"),
        (0x68, F33, "8"), (0x69, F34, "9"), (0x6a, F35, "*"), (0x6b, Plus, "+"), (0x6d, Cut, "-"), (0x6e, Copy, "."), (0x6f, Paste, "/"),
    ]
};
/// The keys whose cap depends on the keyboard's language, by their place (scan code). The game takes the letters of a set for the places
/// they have on the American keyboard (MapVirtualKeyExW with 0409, then with the language in use) and writes on its buttons what stands there.
const PLACES: [(u32, &[Key]); 4] = {
    use Key::*;
    [
        (0x0c, &[Minus, Equals]),
        (0x10, &[Q, W, E, R, T, Y, U, I, O, P, OpenBracket, CloseBracket]),
        (0x1e, &[A, S, D, F, G, H, J, K, L, Semicolon, Quote, Backtick]),
        (0x2b, &[Backslash, Z, X, C, V, B, N, M, Comma, Period, Slash]),
    ]
};
/// What the key at this place says in the language of the keyboard.
fn cap(key: Key) -> Option<String> {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetKeyboardLayout(thread: u32) -> isize;
        fn MapVirtualKeyExW(code: u32, how: u32, layout: isize) -> u32;
    }
    let scan = PLACES.iter().find_map(|(first, keys)| keys.iter().position(|other| *other == key).map(|k| first + k as u32))?;
    // SAFETY: both only look something up.
    let letter = unsafe {
        let layout = GetKeyboardLayout(0);
        MapVirtualKeyExW(MapVirtualKeyExW(scan, 1, layout), 2, layout) // scan code to key, key to letter; the upper bit: an accent
    };
    char::from_u32(letter & 0xffff).filter(|letter| !letter.is_control()).map(|letter| letter.to_uppercase().to_string())
}
/// The key a press is of, by its place.
fn place_of(event: &Event) -> Option<Key> {
    match event {
        Event::Key { key, physical_key, .. } => Some(physical_key.unwrap_or(*key)),
        _ => None,
    }
}
const MOUSE: [(&str, PointerButton, &str); 5] = [
    ("LeftMouseButton", PointerButton::Primary, "Левая кнопка"),
    ("RightMouseButton", PointerButton::Secondary, "Правая кнопка"),
    ("MiddleMouseButton", PointerButton::Middle, "Колесо мыши"),
    ("BackMouseButton", PointerButton::Extra1, "Мышь: назад"),
    ("ForwardMouseButton", PointerButton::Extra2, "Мышь: вперёд"),
];
impl Combo {
    fn parse(text: &str) -> Option<Self> {
        let mut combo = Combo { held: [false; 3], base: Base::None };
        for word in text.split('+').map(str::trim) {
            if let Some(k) = MODIFIERS.iter().position(|name| name.eq_ignore_ascii_case(word)) {
                combo.held[k] = true;
            } else if let Some((_, button, _)) = MOUSE.iter().find(|(name, ..)| name.eq_ignore_ascii_case(word)) {
                combo.base = Base::Mouse(*button);
            } else {
                combo.base = Base::Key(WORDS.iter().find(|(name, _)| name.eq_ignore_ascii_case(word))?.1);
            }
        }
        (combo.base != Base::None || combo.held != [false; 3]).then_some(combo)
    }
    fn words(&self) -> String {
        let base = match self.base {
            Base::None => None,
            Base::Key(key) => WORDS.iter().find(|word| word.1 == key).map(|word| word.0),
            Base::Mouse(button) => MOUSE.iter().find(|word| word.1 == button).map(|word| word.0),
        };
        MODIFIERS.iter().zip(self.held).filter(|(_, held)| *held).map(|(name, _)| *name).chain(base).collect::<Vec<_>>().join("+")
    }
    /// For the eye.
    fn label(&self) -> String {
        let base = match self.base {
            Base::None => None,
            Base::Key(key) => Some(match key {
                Key::Space => "Пробел".to_owned(),
                Key::Escape => "Esc".to_owned(),
                key => match PAD.iter().find(|pad| pad.1 == key) {
                    Some(pad) => format!("Ц {}", pad.2),
                    None => cap(key).unwrap_or_else(|| key.symbol_or_name().to_owned()),
                },
            }),
            Base::Mouse(button) => MOUSE.iter().find(|word| word.1 == button).map(|word| word.2.to_owned()),
        };
        ["Ctrl", "Alt", "Shift"].iter().zip(self.held).filter(|(_, held)| *held).map(|(name, _)| (*name).to_owned()).chain(base).collect::<Vec<_>>().join("+")
    }
    /// It ends the waiting for a key.
    fn is_escape(&self) -> bool {
        *self == Combo { held: [false; 3], base: Base::Key(Key::Escape) }
    }
    fn weight(&self) -> usize {
        self.held.iter().filter(|held| **held).count()
    }
    /// The modifiers it asks for are down, and no other but the one that queues orders.
    fn fits(&self, now: [bool; 3]) -> bool {
        let queue = QUEUE.load(Relaxed) as usize;
        (0..3).all(|k| self.held[k] == now[k] || (k == queue && now[k]))
    }
}
/// [Modifiers] QueueCommand of the set: which of MODIFIERS puts an order behind the others.
static QUEUE: AtomicU32 = AtomicU32::new(SHIFT);
const SHIFT: u32 = 2;
/// An order that is given now waits for those before it.
pub fn queued(input: &egui::InputState) -> bool {
    modifiers(input).get(QUEUE.load(Relaxed) as usize).is_some_and(|is| *is)
}
fn modifiers(input: &egui::InputState) -> [bool; 3] {
    flags(input.modifiers)
}
fn flags(m: egui::Modifiers) -> [bool; 3] {
    [m.ctrl || m.command, m.alt, m.shift]
}

// ---- presets

/// The game's GlobalQuickCastMode and what [QuickCastModes] says of an ability's button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cast {
    #[default]
    Off,
    On,
    OnUp,
}
const CASTS: [(Cast, &str, &str); 3] = [(Cast::Off, "Off", "По щелчку"), (Cast::On, "On", "Сразу"), (Cast::OnUp, "OnUp", "При отпускании")];
impl Cast {
    fn parse(text: &str) -> Self {
        CASTS.iter().find(|cast| cast.1.eq_ignore_ascii_case(text.trim())).map_or(Cast::Off, |cast| cast.0)
    }
    fn word(self) -> &'static str {
        CASTS.iter().find(|cast| cast.0 == self).map_or("Off", |cast| cast.1)
    }
}
/// A .StormHotkeys: sections in their order, lines of a section in theirs.
#[derive(Clone, Debug, PartialEq)]
struct File {
    sections: Vec<(String, Vec<(String, String)>)>,
}
impl Default for File {
    fn default() -> Self {
        Self::parse("[Settings]\nGrid=1\nGlobalQuickCastMode=Off\n[Hotkeys]\n[Commands]\n[QuickCastModes]\n[Modifiers]\nQueueCommand=Shift\nAnnounce=Alt\n")
    }
}
impl File {
    fn parse(text: &str) -> Self {
        let mut sections: Vec<(String, Vec<(String, String)>)> = Vec::new();
        for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
            if let Some(name) = line.strip_prefix('[').and_then(|line| line.strip_suffix(']')) {
                sections.push((name.to_owned(), Vec::new()));
            } else if let (Some((name, value)), Some(section)) = (line.split_once('='), sections.last_mut()) {
                section.1.push((name.trim().to_owned(), value.trim().to_owned()));
            }
        }
        Self { sections }
    }
    fn text(&self) -> String {
        self.sections.iter().map(|(name, lines)| format!("[{name}]\r\n{}\r\n", lines.iter().map(|(name, value)| format!("{name}={value}\r\n")).collect::<String>())).collect()
    }
    fn get(&self, section: &str, name: &str) -> Option<&str> {
        self.sections.iter().find(|s| s.0 == section)?.1.iter().find(|line| line.0 == name).map(|line| line.1.as_str())
    }
    fn set(&mut self, section: &str, name: &str, value: Option<String>) {
        if !self.sections.iter().any(|s| s.0 == section) {
            self.sections.push((section.to_owned(), Vec::new()));
        }
        let Some((_, lines)) = self.sections.iter_mut().find(|s| s.0 == section) else { return };
        let at = lines.iter().position(|line| line.0 == name);
        match (at, value) {
            (Some(k), Some(value)) => lines[k].1 = value,
            (Some(k), None) => drop(lines.remove(k)),
            (None, Some(value)) => lines.push((name.to_owned(), value)),
            (None, None) => {}
        }
    }
}
const EXTENSION: &str = "StormHotkeys";
/// The game's keys at first; it is no file and does not change.
const STANDARD: &str = "Стандартные (как в игре)";
/// In the file with the choice, for STANDARD: an empty one follows the game.
const ALWAYS_STANDARD: &str = "*";

struct Keys {
    /// None: the standard ones, or the game's.
    preset: Option<String>,
    /// The set that is chosen in the game is used as it is there, and read anew with every start: its name, or None when the game has its standard
    /// one. So it is at first; a change of a key makes a set of the client's own from it.
    follows: Option<Option<String>>,
    file: File,
    combos: BTreeMap<&'static str, Vec<Combo>>,
    /// The modifiers in the picture before, for what consists of them alone.
    before: [bool; 3],
    /// By the place of a key, what egui calls it: it knows the keys that are down by that name.
    names: BTreeMap<Key, Key>,
    /// Keys of one's own animations (animations/mod.rs), beside the presets: they stay whichever is chosen. A key may be on several of them, each for
    /// another hero.
    own: Vec<(Combo, String)>,
    /// Those of what goes on (a scenario's actions), before all others.
    of_a_scenario: Vec<(Combo, String)>,
    /// The names behind the keys that went down in this picture.
    called: Vec<(Whose, String)>,
    /// Who else waits for a press (`key_button`).
    other_waits: Option<egui::Id>,
    page: Page,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    Animation,
    Scenario,
}
#[derive(Default)]
struct Page {
    /// The command and which of its two keys waits for a press.
    waits: Option<(&'static str, usize)>,
    /// The name being typed: for a new preset or another name.
    naming: Option<(bool, String)>,
    /// The game's own files, looked up when the list is opened.
    found: Option<Vec<Found>>,
    to_delete: bool,
    said: String,
    /// The picture it was drawn in last: a page that is left waits for no key.
    drawn: u64,
}
struct Found {
    name: String,
    path: PathBuf,
    /// The one the game itself uses now.
    used: bool,
}
fn folder() -> PathBuf {
    crate::portable_state_root().join("hotkeys")
}
fn path_of(preset: &str) -> PathBuf {
    folder().join(format!("{preset}.{EXTENSION}"))
}
fn choice() -> PathBuf {
    folder().join("current.txt")
}
fn read(path: &Path) -> Option<File> {
    std::fs::read(path).ok().map(|bytes| File::parse(&String::from_utf8_lossy(&bytes)))
}
fn own_file() -> PathBuf {
    folder().join("animations.txt")
}
impl Keys {
    fn nothing() -> Self {
        Self {
            preset: None, follows: None, file: File::default(), combos: BTreeMap::new(), before: [false; 3], names: BTreeMap::new(), own: Vec::new(), of_a_scenario: Vec::new(), called: Vec::new(),
            other_waits: None, page: Page::default(),
        }
    }
    fn load() -> Self {
        let chosen = std::fs::read_to_string(choice()).unwrap_or_default().trim().to_owned();
        let mut keys = Self::nothing();
        keys.own = std::fs::read_to_string(own_file()).unwrap_or_default().lines().filter_map(|line| line.split_once('=')).filter_map(|(combo, name)| Some((Combo::parse(combo)?, name.to_owned()))).collect();
        match chosen.as_str() {
            ALWAYS_STANDARD => keys.choose(None),
            name if !name.is_empty() && path_of(name).is_file() => keys.choose(Some(chosen)),
            _ => keys.follow(),
        }
        keys
    }
    /// What is set up in the game, of the account that played last.
    fn follow(&mut self) {
        let used = used_in_the_game().and_then(|(name, path)| Some((name, read(&path)?)));
        let (name, file) = used.map_or((None, File::default()), |(name, file)| (Some(name), file));
        (self.follows, self.file, self.preset) = (Some(name), file, None);
        self.page.to_delete = false;
        self.understand();
        self.remember("");
    }
    fn remember(&self, choice_is: &str) {
        let _ = std::fs::create_dir_all(folder());
        let _ = std::fs::write(choice(), choice_is);
    }
    fn title(&self) -> String {
        match (&self.preset, &self.follows) {
            (Some(name), _) => name.clone(),
            (None, Some(name)) => title_of_the_game(name.as_deref()),
            (None, None) => STANDARD.to_owned(),
        }
    }
    fn choose(&mut self, preset: Option<String>) {
        self.file = preset.as_ref().and_then(|name| read(&path_of(name))).unwrap_or_default();
        (self.preset, self.follows) = (preset, None);
        self.page.to_delete = false;
        self.understand();
        self.remember(self.preset.as_deref().unwrap_or(ALWAYS_STANDARD));
    }
    fn understand(&mut self) {
        self.combos = ENTRIES.iter().map(|entry| {
            let keys = self.file.get("Hotkeys", entry.name).unwrap_or(entry.keys);
            (entry.name, keys.split(',').filter_map(Combo::parse).collect())
        }).collect();
        for (name, first) in BUTTONS {
            self.combos.insert(name, self.file.get("Hotkeys", name).unwrap_or(first).split(',').filter_map(Combo::parse).collect());
        }
        let queue = self.file.get("Modifiers", "QueueCommand").and_then(|name| MODIFIERS.iter().position(|other| other.eq_ignore_ascii_case(name)));
        QUEUE.store(queue.map_or(SHIFT, |k| k as u32), Relaxed);
    }
    fn is_for_the_left_hand(&self) -> bool {
        LEFT_HAND.iter().all(|(name, button)| self.combos[*name].iter().map(Combo::words).eq([(*button).to_owned()]))
    }
    /// The preset has changed: a standard one becomes the user's first.
    fn keep(&mut self) {
        if self.preset.is_none() {
            (self.preset, self.follows) = (Some(free_name("Мои клавиши")), None);
        }
        self.understand();
        let Some(name) = &self.preset else { return };
        if let Err(error) = std::fs::create_dir_all(folder())
            .and_then(|_| std::fs::write(path_of(name), self.file.text()))
            .and_then(|_| std::fs::write(choice(), name)) {
            self.page.said = format!("Набор не сохранился: {error}");
        }
    }
    /// What this key does now: in the views of a person the keys of their group are theirs alone.
    fn counts(&self, entry: &Entry, combo: &Combo) -> bool {
        let person = IN_PERSON.load(Relaxed);
        (entry.group == PERSON) == (person && self.of_a_person(combo))
    }
    fn of_a_person(&self, combo: &Combo) -> bool {
        ENTRIES.iter().filter(|entry| entry.group == PERSON).any(|entry| self.combos[entry.name].contains(combo))
    }
    /// The keys of a command that work now.
    fn working(&self, entry: &Entry) -> Vec<Combo> {
        self.combos[entry.name].iter().filter(|combo| self.counts(entry, combo)).copied().collect()
    }
    /// The first key that does what this slot's button does.
    fn of_the_slot(&self, slot: &str) -> Option<Combo> {
        ENTRIES.iter().filter(|entry| matches!(entry.act, Act::Slot(own) if own == slot)).find_map(|entry| self.working(entry).first().copied())
    }
    /// The game's own rule: a key belongs to one command of the kind; the other one loses it.
    fn bind(&mut self, name: &'static str, k: usize, combo: Option<Combo>) {
        self.change_binding(name, k, combo);
        self.keep();
    }
    fn change_binding(&mut self, name: &'static str, k: usize, combo: Option<Combo>) {
        let mut own = self.combos.get(name).cloned().unwrap_or_default();
        own.truncate(2);
        let of_a_person = ENTRIES.iter().any(|entry| entry.name == name && entry.group == PERSON);
        match combo {
            Some(combo) => {
                // Re-recording the primary key must not discard the secondary key.
                if let Some(old) = own.iter().position(|other| *other == combo) {
                    if k < own.len() { own.swap(old, k); }
                } else if k < own.len() {
                    own[k] = combo;
                } else {
                    own.push(combo);
                }
                let animations = self.own.len();
                self.own.retain(|other| other.0 != combo);
                if self.own.len() != animations {
                    self.page.said = format!("{} больше не на своей анимации", combo.label());
                    self.keep_own();
                }
                for entry in &ENTRIES {
                    let theirs = self.combos.get(entry.name).cloned().unwrap_or_default();
                    if entry.name != name && (entry.group == PERSON) == of_a_person && theirs.contains(&combo) {
                        self.page.said = format!("{} больше не на «{}»", combo.label(), entry.title);
                        self.write(entry.name, theirs.into_iter().filter(|other| *other != combo).collect());
                    }
                }
            }
            None if k < own.len() => drop(own.remove(k)),
            None => return,
        }
        self.write(name, own);
    }
    fn keep_own(&mut self) {
        let text: String = self.own.iter().map(|(combo, name)| format!("{}={name}\n", combo.words())).collect();
        if let Err(error) = std::fs::create_dir_all(folder()).and_then(|_| std::fs::write(own_file(), text)) {
            self.page.said = format!("Клавиши анимаций не сохранились: {error}");
        }
    }
    fn write(&mut self, name: &'static str, combos: Vec<Combo>) {
        let text = combos.iter().map(Combo::words).collect::<Vec<_>>().join(",");
        let first = ENTRIES.iter().find(|entry| entry.name == name).map_or("", |entry| entry.keys);
        self.file.set("Hotkeys", name, (text != first).then_some(text));
        self.combos.insert(name, combos);
    }
    /// The game keeps it by the ability, not by its button (0x6a1290: by the entry's place in the catalog): `attack`, `RaynorRaynorsRaidersRedirect`.
    fn cast(&self, ability: &str) -> Cast {
        let ability = ability.split(',').next().unwrap_or_default();
        let own = self.file.sections.iter().find(|section| section.0 == "QuickCastModes").and_then(|section| section.1.iter().find(|line| line.0.eq_ignore_ascii_case(ability)));
        Cast::parse(own.map(|line| line.1.as_str()).or(self.file.get("Settings", "GlobalQuickCastMode")).unwrap_or("Off"))
    }
}
fn free_name(name: &str) -> String {
    (1..).map(|k| if k == 1 { name.to_owned() } else { format!("{name} {k}") }).find(|name| !path_of(name).exists()).unwrap_or_default()
}
fn keys() -> MutexGuard<'static, Keys> {
    static KEYS: OnceLock<Mutex<Keys>> = OnceLock::new();
    KEYS.get_or_init(|| Mutex::new(Keys::load())).lock().unwrap_or_else(|error| error.into_inner())
}

// ---- what is pressed

/// The hero is led from behind or out of his eyes now.
static IN_PERSON: AtomicBool = AtomicBool::new(false);
pub fn in_person(is: bool) {
    IN_PERSON.store(is, Relaxed);
}
/// How fast the mouse turns the head, in percent; kept beside the presets.
static MOUSE_SPEED: AtomicU32 = AtomicU32::new(0);
const MOUSE_SPEEDS: std::ops::RangeInclusive<u32> = 10..=400;
fn mouse_file() -> PathBuf {
    folder().join("mouse.txt")
}
pub fn mouse_speed() -> u32 {
    if MOUSE_SPEED.load(Relaxed) == 0 {
        let kept = std::fs::read_to_string(mouse_file()).ok().and_then(|text| text.trim().parse::<u32>().ok()).unwrap_or(100);
        MOUSE_SPEED.store(kept.clamp(*MOUSE_SPEEDS.start(), *MOUSE_SPEEDS.end()), Relaxed);
    }
    MOUSE_SPEED.load(Relaxed)
}

pub fn capturing(context: &egui::Context) -> bool {
    let keys = keys();
    (keys.page.waits.is_some() || keys.other_waits.is_some()) && keys.page.drawn + 2 >= context.cumulative_pass_nr()
}

/// The commands whose keys went down in this picture. Asked once a picture.
pub fn pressed(context: &egui::Context) -> Vec<(&'static str, Act)> {
    let mut keys = keys();
    if keys.page.drawn + 2 < context.cumulative_pass_nr() {
        (keys.page.waits, keys.other_waits) = (None, None);
    }
    let waits = keys.page.waits.is_some() || keys.other_waits.is_some();
    // a scenario asks for its own when the match has gone on, and that may be some pictures later
    keys.called.retain(|one| one.0 == Whose::Scenario);
    context.input(|input| keys.names.extend(input.events.iter().filter_map(|event| match event {
        Event::Key { key, pressed: true, .. } => Some((place_of(event)?, *key)),
        _ => None,
    })));
    let (now, bases) = context.input(|input| {
        let bases: Vec<(Base, [bool; 3])> = input.events.iter().filter_map(|event| match event {
            Event::Key { pressed: true, repeat: false, modifiers, .. } => Some((Base::Key(place_of(event)?), flags(*modifiers))),
            Event::PointerButton { button, pressed: true, modifiers, .. } => Some((Base::Mouse(*button), flags(*modifiers))),
            _ => None,
        }).collect();
        (modifiers(input), bases)
    });
    if waits {
        return Vec::new();
    }
    let before = std::mem::replace(&mut keys.before, now);
    let mut all = Vec::new();
    for (base, held) in bases {
        let of = |all: &[(Combo, String)]| -> Vec<String> { all.iter().filter(|(combo, _)| combo.base == base && combo.fits(held)).map(|own| own.1.clone()).collect() };
        let (scenario, animations) = (of(&keys.of_a_scenario), of(&keys.own));
        if !scenario.is_empty() {
            keys.called.extend(scenario.into_iter().map(|name| (Whose::Scenario, name)));
            continue;
        }
        keys.called.extend(animations.into_iter().map(|name| (Whose::Animation, name)));
        let fit = |entry: &Entry| keys.combos[entry.name].iter().filter(|combo| combo.base == base && combo.fits(held) && keys.counts(entry, combo)).map(Combo::weight).max();
        let Some(most) = ENTRIES.iter().filter_map(|entry| fit(entry)).max() else { continue };
        all.extend(ENTRIES.iter().filter(|entry| fit(entry) == Some(most)).map(|entry| (entry.name, entry.act)));
    }
    if now != before {
        all.extend(ENTRIES.iter().filter(|entry| keys.combos[entry.name].iter().any(|combo| combo.base == Base::None && combo.held == now && keys.counts(entry, combo))).map(|entry| (entry.name, entry.act)));
    }
    all
}
/// The key of this command went down in this picture, and it is the engine's: for the commands that are nothing of the hero's card.
pub fn went_down(ui: &egui::Ui, name: &str) -> bool {
    let keys = keys();
    if ui.ctx().wants_keyboard_input() || keys.page.waits.is_some() || keys.other_waits.is_some() {
        return false;
    }
    let Some(entry) = ENTRIES.iter().find(|entry| entry.name == name) else { return false };
    let all = keys.working(entry);
    ui.input(|input| {
        input.focused && input.events.iter().any(|event| match event {
            Event::Key { pressed: true, repeat: false, modifiers, .. } => place_of(event).is_some_and(|key| all.iter().any(|combo| combo.base == Base::Key(key) && combo.fits(flags(*modifiers)))),
            Event::PointerButton { button, pressed: true, modifiers, .. } => all.iter().any(|combo| combo.base == Base::Mouse(*button) && combo.fits(flags(*modifiers))),
            _ => false,
        })
    })
}
/// Whether a button of the mouse that does this (BUTTONS, or a command that has one) was pressed in this picture, or is down. The modifiers do not
/// matter: they say what else it does.
pub fn button_went_down(input: &egui::InputState, name: &str) -> bool {
    buttons(name).into_iter().any(|button| input.pointer.button_pressed(button))
}
pub fn button_is_down(input: &egui::InputState, name: &str) -> bool {
    buttons(name).into_iter().any(|button| input.pointer.button_down(button))
}
pub fn buttons(name: &str) -> Vec<PointerButton> {
    keys().combos.get(name).into_iter().flatten().filter_map(|combo| match combo.base { Base::Mouse(button) => Some(button), _ => None }).collect()
}
/// Who was called by a key since `pressed`; each is told once.
pub fn called(whose: Whose) -> Vec<String> {
    let mut keys = keys();
    let (his, others): (Vec<_>, Vec<_>) = std::mem::take(&mut keys.called).into_iter().partition(|one| one.0 == whose);
    keys.called = others;
    his.into_iter().map(|one| one.1).collect()
}
/// The keys of what goes on now; none: it is over.
pub fn of_a_scenario(all: &[(String, String)]) {
    let mut keys = keys();
    keys.called.retain(|one| one.0 != Whose::Scenario);
    keys.of_a_scenario = all.iter().filter_map(|(combo, name)| Some((Combo::parse(combo)?, name.clone()))).collect();
}
/// As if the key had been pressed: for the trials.
#[cfg(all(windows, feature = "engine"))]
pub fn press_of_a_scenario(combo: &str) {
    let combo = Combo::parse(combo);
    let mut keys = keys();
    let names: Vec<String> = keys.of_a_scenario.iter().filter(|own| Some(own.0) == combo).map(|own| own.1.clone()).collect();
    keys.called.extend(names.into_iter().map(|name| (Whose::Scenario, name)));
}
/// The key of an animation, as a file writes it and for the eye.
pub fn of_an_animation(name: &str) -> Option<(String, String)> {
    keys().own.iter().find(|own| own.1 == name).map(|own| (own.0.words(), own.0.label()))
}
/// All that a key plays: for the trials.
#[cfg(all(windows, feature = "engine"))]
pub fn on_the_key(combo: &str) -> Vec<String> {
    let combo = Combo::parse(combo);
    keys().own.iter().filter(|own| Some(own.0) == combo).map(|own| own.1.clone()).collect()
}
/// An animation gets this key. A command that had it loses it, as among the commands themselves; `beside` tells of another animation whether it may
/// keep the same one (it is for another hero). What was taken is said.
pub fn bind_animation(name: &str, combo: Option<&str>, beside: impl Fn(&str) -> bool) -> Option<String> {
    let mut keys = keys();
    keys.own.retain(|own| own.1 != name);
    let mut said = None;
    if let Some(combo) = combo.and_then(Combo::parse) {
        for entry in ENTRIES.iter().filter(|entry| entry.group != PERSON) {
            let theirs = keys.combos.get(entry.name).cloned().unwrap_or_default();
            if theirs.contains(&combo) {
                said = Some(format!("{} больше не на «{}»", combo.label(), entry.title));
                keys.write(entry.name, theirs.into_iter().filter(|other| *other != combo).collect());
                keys.keep();
            }
        }
        keys.own.retain(|own| own.0 != combo || beside(&own.1));
        keys.own.push((combo, name.to_owned()));
    }
    keys.keep_own();
    said
}
/// An animation has another name, or is no more.
pub fn animation_is(old: &str, new: Option<&str>) {
    let mut keys = keys();
    match new {
        Some(new) => keys.own.iter_mut().filter(|own| own.1 == old).for_each(|own| own.1 = new.to_owned()),
        None => keys.own.retain(|own| own.1 != old),
    }
    keys.keep_own();
}
pub fn label_of_combo(combo: &str) -> String {
    Combo::parse(combo).map_or_else(String::new, |combo| combo.label())
}
/// A button that shows a key and takes another one: a press on it waits for the key, the right button takes it away. Some: what is now to stand there.
pub fn key_button(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, combo: Option<&str>) -> Option<Option<String>> {
    let id = ui.id().with(id);
    let mut keys = keys();
    let waits = keys.other_waits == Some(id);
    let text = if waits { "Нажмите…".to_owned() } else { combo.and_then(Combo::parse).map_or("Клавиша".to_owned(), |combo| combo.label()) };
    let button = ui.add(egui::Button::new(RichText::new(text).size(13.0)).min_size(Vec2::new(88.0, 28.0)).selected(waits)).on_hover_text("Щелчок: назначить клавишу. Правая кнопка: убрать");
    if waits {
        keys.page.drawn = ui.ctx().cumulative_pass_nr();
        if let Some(heard) = hear(ui.ctx(), &mut keys) {
            keys.other_waits = None;
            return (!heard.is_escape()).then(|| Some(heard.words()));
        }
    }
    if button.clicked() {
        (keys.other_waits, keys.before, keys.page.drawn) = ((!waits).then_some(id), [false; 3], ui.ctx().cumulative_pass_nr());
    } else if button.secondary_clicked() && combo.is_some() {
        return Some(None);
    }
    None
}
/// Camera follow must obey the same modifiers and view as the initial press.
/// Cast-on-release intentionally uses held() instead.
pub fn center_down(input: &egui::InputState) -> bool {
    let keys = keys();
    if !input.focused || keys.page.waits.is_some() || keys.other_waits.is_some() { return false; }
    let now = modifiers(input);
    let Some(entry) = ENTRIES.iter().find(|e| e.name == "CameraCenter") else { return false };
    keys.combos[entry.name].iter().any(|combo| keys.counts(entry, combo) && combo.fits(now) && match combo.base {
        Base::None => combo.held == now,
        Base::Key(key) => input.key_down(keys.names.get(&key).copied().unwrap_or(key)),
        Base::Mouse(button) => input.pointer.button_down(button),
    })
}
/// The key of this command is down.
pub fn held(input: &egui::InputState, name: &str) -> bool {
    let (keys, now) = (keys(), modifiers(input));
    keys.page.waits.is_none() && keys.combos.get(name).is_some_and(|combos| combos.iter().any(|combo| match combo.base {
        Base::None => combo.held == now,
        Base::Key(key) => input.key_down(keys.names.get(&key).copied().unwrap_or(key)), // a modifier that went up first does not let the key go
        Base::Mouse(button) => input.pointer.button_down(button),
    }))
}
/// A press as egui is told of it, before it sees it.
pub fn is_of(name: &str, event: &Event, held: egui::Modifiers) -> bool {
    let Some(key) = place_of(event) else { return false };
    let now = [held.ctrl || held.command, held.alt, held.shift];
    let keys = keys();
    let of = |name: &str, now: [bool; 3]| keys.combos.get(name).is_some_and(|combos| combos.iter().any(|combo| combo.base == Base::Key(key) && combo.fits(now)));
    if of(name, now) {
        return true;
    }
    // the table has two commands: one opens and closes it, the other shows it as long as it is held
    let (Event::Key { pressed, repeat, .. }, true) = (event, name == "HeroLeaderPanel") else { return false };
    match (*pressed, TABLE.load(Relaxed)) {
        (true, 0) if !repeat && of(HELD_TABLE, now) => TABLE.store(1, Relaxed),
        (true, 1) => return of(HELD_TABLE, now),
        (false, 1) if keys.combos[HELD_TABLE].iter().any(|combo| combo.base == Base::Key(key)) => TABLE.store(2, Relaxed),
        _ => return false,
    }
    true
}
const HELD_TABLE: &str = "QuickHeroLeaderPanel";
/// 1: its key is held, 2: it was let go.
static TABLE: AtomicU32 = AtomicU32::new(0);
/// The table that was shown for as long as its key is held is to go; told once.
pub fn table_let_go(focused: bool) -> bool {
    let over = |is: u32| TABLE.compare_exchange(is, 0, Relaxed, Relaxed).is_ok();
    over(2) || (!focused && over(1))
}
/// What stands on the button of a slot of the hero's card.
pub fn label(slot: &str) -> String {
    let keys = keys();
    keys.of_the_slot(slot).map(|combo| combo.label()).unwrap_or_default()
}
/// The panels the engine opens itself when it hears their key, and the key it hears for them, whatever the user's is: as they are at first.
/// The steps of the camera's distance are the engine's own too (0x6ea300).
pub const PANELS: [(&str, u8, bool); 7] = [
    ("QuickHeroTalentPanel", 0x71, true), ("QuickHeroDeathRecapPanel", 0x72, true), ("CurrentSelectionInfoPanel", b'C', false),
    ("CameraZoomNext", 0x22, false), ("CameraZoomPrev", 0x21, false), ("CameraZoomLast", 0x23, false), ("CameraZoomFirst", 0x24, false),
];
/// The set as the engine is to show it. The table of heroes stays on Tab for it: that is the key the client presses there for the user's.
pub fn for_the_engine() -> String {
    let keys = keys();
    let mut file = keys.file.clone();
    if IN_PERSON.load(Relaxed) {
        for entry in ENTRIES.iter().filter(|entry| entry.group == 0) {
            let Act::Slot(slot) = entry.act else { continue };
            if keys.working(entry).is_empty() {
                file.set("Hotkeys", entry.name, Some(keys.of_the_slot(slot).map(|combo| combo.words()).unwrap_or_default()));
            }
        }
    }
    for name in ["HeroLeaderPanel"].into_iter().chain(PANELS.map(|panel| panel.0)) {
        file.set("Hotkeys", name, None);
    }
    file.text()
}
pub fn label_of(name: &str) -> String {
    keys().combos.get(name).and_then(|combos| combos.first()).map(Combo::label).unwrap_or_default()
}
/// How this ability is cast.
pub fn cast(ability: &str) -> Cast {
    keys().cast(ability)
}
/// The switch of the menu over the picture.
pub fn cast_of_all() -> Cast {
    keys().cast("")
}
pub fn cast_all(cast: Cast) {
    let mut keys = keys();
    keys.file.set("Settings", "GlobalQuickCastMode", Some(cast.word().to_owned()));
    keys.keep();
}

// ---- the page

fn title_of_the_game(name: Option<&str>) -> String {
    match name {
        Some(name) => format!("Как сейчас в игре: {name}"),
        None => "Как сейчас в игре: стандартные".to_owned(),
    }
}
/// The folder of the game's account whose settings were written last: who played last.
pub fn last_account() -> Option<PathBuf> {
    let accounts = PathBuf::from(std::env::var_os("USERPROFILE")?).join("Documents/Heroes of the Storm/Accounts");
    Some(std::fs::read_dir(accounts).ok()?.flatten().map(|entry| entry.path())
        .filter_map(|account| Some((std::fs::metadata(account.join("Variables.txt")).ok()?.modified().ok()?, account))).max()?.1)
}
/// The set the game uses: its name and file.
fn used_in_the_game() -> Option<(String, PathBuf)> {
    let last = last_account()?;
    let settings = String::from_utf8_lossy(&std::fs::read(last.join("Variables.txt")).ok()?).into_owned();
    let used = settings.lines().find_map(|line| line.trim().strip_prefix("hotkeyprofile="))?.trim().to_lowercase();
    std::fs::read_dir(last.join("Hotkeys")).ok()?.flatten().map(|entry| entry.path()).find_map(|path| {
        let is = path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case(EXTENSION));
        let name = path.file_stem()?.to_string_lossy().into_owned();
        (is && name.to_lowercase() == used).then_some((name, path))
    })
}
/// The game's own presets, of all its accounts. The folders' names are account numbers: they are not shown.
fn found() -> Vec<Found> {
    let Some(home) = std::env::var_os("USERPROFILE") else { return Vec::new() };
    let accounts = PathBuf::from(home).join("Documents/Heroes of the Storm/Accounts");
    let mut all: Vec<Found> = Vec::new();
    let mut seen: Vec<(String, Vec<u8>)> = Vec::new();
    for account in std::fs::read_dir(accounts).into_iter().flatten().flatten().map(|entry| entry.path()) {
        let used = std::fs::read(account.join("Variables.txt")).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default();
        let used = used.lines().find_map(|line| line.trim().strip_prefix("hotkeyprofile=")).unwrap_or_default().to_owned();
        for path in std::fs::read_dir(account.join("Hotkeys")).into_iter().flatten().flatten().map(|entry| entry.path()) {
            let is = path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case(EXTENSION));
            let (true, Some(name), Ok(bytes)) = (is, path.file_stem().map(|name| name.to_string_lossy().into_owned()), std::fs::read(&path)) else { continue };
            let used = !used.is_empty() && used.trim().to_lowercase() == name.to_lowercase();
            if let Some(k) = seen.iter().position(|other| *other == (name.clone(), bytes.clone())) {
                all[k].used |= used;
                continue;
            }
            seen.push((name.clone(), bytes));
            all.push(Found { name, path, used });
        }
    }
    all
}
fn presets() -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(folder()).into_iter().flatten().flatten().map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case(EXTENSION)))
        .filter_map(|path| path.file_stem().map(|name| name.to_string_lossy().into_owned())).collect();
    all.sort_unstable();
    all
}
fn import(keys: &mut Keys, path: &Path, name: &str) {
    let Some(file) = read(path).filter(|file| file.sections.iter().any(|section| section.0 == "Hotkeys")) else {
        keys.page.said = format!("{name}: это не набор клавиш игры");
        return;
    };
    let name = free_name(name);
    let _ = std::fs::create_dir_all(folder());
    if let Err(error) = std::fs::write(path_of(&name), file.text()) {
        keys.page.said = format!("Набор не сохранился: {error}");
        return;
    }
    keys.page.said = format!("Загружен набор «{name}»");
    keys.choose(Some(name));
}
/// A press while a command waits for its key.
fn listen(context: &egui::Context, keys: &mut Keys) {
    let Some((name, k)) = keys.page.waits else { return };
    let Some(combo) = hear(context, keys) else { return };
    keys.page.waits = None;
    if !combo.is_escape() {
        keys.bind(name, k, Some(combo));
    }
}
/// The key that is pressed now, for who waits for one.
fn hear(context: &egui::Context, keys: &mut Keys) -> Option<Combo> {
    let combo = context.input_mut(|input| {
        let now = modifiers(input);
        let base = input.events.iter().find_map(|event| match event {
            Event::Key { pressed: true, repeat: false, modifiers, .. } => place_of(event).filter(|key| WORDS.iter().any(|word| word.1 == *key)).map(|key| (Base::Key(key), flags(*modifiers))),
            // the plain buttons are for clicks
            Event::PointerButton { button: PointerButton::Primary | PointerButton::Secondary, .. } if now == [false; 3] => None,
            Event::PointerButton { button, pressed: true, modifiers, .. } if MOUSE.iter().any(|word| word.1 == *button) => Some((Base::Mouse(*button), flags(*modifiers))),
            _ => None,
        });
        let alone = now == [false; 3] && keys.before != [false; 3]; // the modifiers let go with nothing else pressed
        input.events.retain(|event| !matches!(event, Event::Key { .. } | Event::Text(_)));
        match base {
            Some((base, held)) => Some(Combo { held, base }),
            None if alone => Some(Combo { held: keys.before, base: Base::None }),
            None => {
                keys.before = std::array::from_fn(|k| keys.before[k] || now[k]);
                None
            }
        }
    });
    if combo.is_some() {
        keys.before = [false; 3];
    }
    combo
}

/// The page of the settings, and the window over the picture.
pub fn page(ui: &mut egui::Ui, app: &NativeApp) {
    let mut guard = keys();
    let keys = &mut *guard;
    keys.page.drawn = ui.ctx().cumulative_pass_nr();
    listen(ui.ctx(), keys);
    let p = kit::pal(ui);
    for file in ui.input(|input| input.raw.dropped_files.clone()) {
        if let Some(path) = file.path.filter(|path| path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case(EXTENSION))) {
            let name = path.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            import(keys, &path, &name);
        }
    }
    kit::settings_card(ui, icons::GAME_CONTROLLER, "Набор клавиш", "Файлы наборов те же, что у игры", |ui| {
        let now = (keys.preset.clone(), keys.follows.is_some());
        let mut chosen = now.clone();
        egui::ComboBox::from_id_salt("hotkeys preset").width(240.0).selected_text(keys.title()).show_ui(ui, |ui| {
            let name = match &keys.follows {
                Some(name) => title_of_the_game(name.as_deref()),
                None => "Как сейчас в игре".to_owned(),
            };
            ui.selectable_value(&mut chosen, (None, true), name);
            ui.selectable_value(&mut chosen, (None, false), STANDARD);
            for name in presets() {
                ui.selectable_value(&mut chosen, (Some(name.clone()), false), name);
            }
        });
        if chosen != now {
            match chosen {
                (None, true) => keys.follow(),
                (preset, _) => keys.choose(preset),
            }
            keys.page.said.clear();
        }
    });
    ui.horizontal_wrapped(|ui| {
        if kit::button(ui, None, "Сохранить как…", false).clicked() {
            keys.page.naming = Some((true, free_name(keys.preset.as_deref().unwrap_or("Мои клавиши"))));
        }
        if keys.preset.is_some() {
            if kit::button(ui, None, "Переименовать", false).clicked() {
                keys.page.naming = Some((false, keys.preset.clone().unwrap_or_default()));
            }
            let sure = keys.page.to_delete;
            if kit::button(ui, None, if sure { "Точно удалить?" } else { "Удалить" }, false).clicked() {
                keys.page.to_delete = !sure;
                if let (true, Some(name)) = (sure, keys.preset.clone()) {
                    keys.page.said = match std::fs::remove_file(path_of(&name)) {
                        Ok(()) => format!("Набор «{name}» удалён"),
                        Err(error) => format!("Набор не удалился: {error}"),
                    };
                    keys.choose(None);
                }
            }
            if kit::button(ui, None, "Вернуть стандартные клавиши", false).clicked() {
                for name in ENTRIES.iter().map(|entry| entry.name).chain(BUTTONS.map(|button| button.0)) {
                    keys.file.set("Hotkeys", name, None);
                }
                keys.file.set("Modifiers", "QueueCommand", Some(MODIFIERS[SHIFT as usize].to_owned()));
                keys.keep();
            }
        }
        if kit::button(ui, None, "Взять из игры…", false).clicked() {
            keys.page.found = if keys.page.found.is_some() { None } else { Some(found()) };
        }
    });
    if let Some((new, mut name)) = keys.page.naming.take() {
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut name).desired_width(260.0));
            let good = !name.trim().is_empty() && !name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) && !name.trim().ends_with('.');
            let same = keys.preset.as_deref() == Some(name.trim());
            let is_free = !path_of(name.trim()).exists() || (same && !new);
            if ui.add_enabled(good && is_free, egui::Button::new("Готово")).clicked() {
                let to = name.trim().to_owned();
                if let (false, false, Some(old)) = (new, same, keys.preset.clone()) {
                    if let Err(error) = std::fs::rename(path_of(&old), path_of(&to)) {
                        keys.page.said = format!("Набор не переименовался: {error}");
                        return;
                    }
                }
                (keys.preset, keys.follows) = (Some(to), None);
                keys.keep();
            } else if !ui.button("Отмена").clicked() {
                keys.page.naming = Some((new, name.clone()));
            }
            if good && !is_free {
                ui.label(RichText::new("Такой набор уже есть").color(p.text_secondary));
            }
        });
    }
    if let Some(found) = keys.page.found.take() {
        let mut taken = None;
        if found.is_empty() {
            ui.label(RichText::new("У игры на этом компьютере нет своих наборов. Файл .StormHotkeys можно перетащить сюда мышью.").color(p.text_secondary));
        }
        ui.horizontal_wrapped(|ui| {
            for one in &found {
                let title = if one.used { format!("{} (выбран в игре)", one.name) } else { one.name.clone() };
                if kit::button(ui, None, &title, one.used).clicked() {
                    taken = Some((one.path.clone(), one.name.clone()));
                }
            }
        });
        match taken {
            Some((path, name)) => import(keys, &path, &name),
            None => keys.page.found = Some(found),
        }
    }
    if !keys.page.said.is_empty() {
        ui.label(RichText::new(&keys.page.said).color(p.gold));
    }
    ui.add_space(6.0);
    kit::settings_card(ui, icons::LIGHTNING, "Применение способностей", "По щелчку: клавиша показывает прицел, левая кнопка применяет. Сразу: туда, где курсор", |ui| {
        let now = keys.cast("");
        for (cast, _, title) in CASTS.iter().rev() {
            if ui.selectable_label(now == *cast, *title).clicked() {
                keys.file.set("Settings", "GlobalQuickCastMode", Some(cast.word().to_owned()));
                keys.keep();
            }
        }
    });
    kit::settings_card(ui, icons::MOUSE, "Мышь для левши", "Правая кнопка выбирает, левая отдаёт приказы. Прицел способности остаётся на левой", |ui| {
        let mut left = keys.is_for_the_left_hand();
        if kit::toggle_switch(ui, &mut left).changed() {
            for (name, button) in LEFT_HAND {
                keys.file.set("Hotkeys", name, left.then(|| button.to_owned()));
            }
            keys.keep();
        }
    });
    kit::settings_card(ui, icons::STACK, "Приказы в очередь", "Пока эта клавиша удерживается, приказ встаёт за теми, что уже отданы", |ui| {
        let now = QUEUE.load(Relaxed);
        for (k, title) in ["Ctrl", "Alt", "Shift"].into_iter().enumerate().rev() {
            if ui.selectable_label(now == k as u32, title).clicked() {
                keys.file.set("Modifiers", "QueueCommand", Some(MODIFIERS[k].to_owned()));
                keys.keep();
            }
        }
    });
    let abilities = crate::engine_ui::abilities(app);
    if !abilities.is_empty() {
        egui::CollapsingHeader::new(RichText::new("Способности выбранного героя по отдельности").color(p.text)).id_salt("hotkeys of the hero").show(ui, |ui| {
            egui::Grid::new("hotkeys casts").num_columns(2).spacing(Vec2::new(24.0, 6.0)).show(ui, |ui| {
                for (title, ability) in abilities {
                    let own = keys.file.get("QuickCastModes", &ability).map(Cast::parse);
                    ui.label(title);
                    ui.horizontal(|ui| {
                        let mut wish = own;
                        ui.selectable_value(&mut wish, None, "Как у всех");
                        for (cast, _, title) in CASTS {
                            ui.selectable_value(&mut wish, Some(cast), title);
                        }
                        if wish != own {
                            keys.file.set("QuickCastModes", &ability, wish.map(|cast| cast.word().to_owned()));
                            keys.keep();
                        }
                    });
                    ui.end_row();
                }
            });
        });
    }
    for (group, (title, about)) in GROUPS.iter().enumerate() {
        ui.add_space(10.0);
        egui::CollapsingHeader::new(kit::semibold(*title, 15.0)).id_salt(("hotkeys group", group)).default_open(group < 3 || group == PERSON).show(ui, |ui| {
            if !about.is_empty() {
                ui.label(RichText::new(*about).size(12.0).color(p.text_secondary));
            }
            if group == PERSON {
                let mut speed = mouse_speed();
                let slider = ui.add(egui::Slider::new(&mut speed, MOUSE_SPEEDS).suffix(" %").text("Чувствительность мыши"));
                if slider.changed() {
                    MOUSE_SPEED.store(speed, Relaxed);
                }
                if slider.drag_stopped() || (slider.changed() && !slider.dragged()) {
                    let _ = std::fs::create_dir_all(folder());
                    let _ = std::fs::write(mouse_file(), speed.to_string());
                }
            }
            egui::Grid::new(("hotkeys grid", group)).num_columns(3).min_col_width(130.0).spacing(Vec2::new(10.0, 6.0)).show(ui, |ui| {
                for entry in ENTRIES.iter().filter(|entry| entry.group == group) {
                    ui.add_sized(Vec2::new(250.0, 26.0), egui::Label::new(entry.title).halign(egui::Align::LEFT));
                    for k in 0..2 {
                        let waits = keys.page.waits == Some((entry.name, k));
                        let text = if waits { "Нажмите клавишу…".to_owned() } else { keys.combos[entry.name].get(k).map_or("—".to_owned(), Combo::label) };
                        let button = ui.add_sized(Vec2::new(150.0, 26.0), egui::Button::new(text).selected(waits)).on_hover_text("Щелчок: назначить. Правая кнопка: убрать");
                        if button.clicked() {
                            (keys.page.waits, keys.before) = (Some((entry.name, k)), [false; 3]);
                            keys.page.said.clear();
                        } else if button.secondary_clicked() {
                            keys.bind(entry.name, k, None);
                        }
                    }
                    ui.end_row();
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_preset_of_the_game_stays_as_it_is() {
        let text = "[Settings]\r\nGrid=1\r\nGlobalQuickCastMode=On\r\n\r\n[Hotkeys]\r\nCommandButton04=Z,BackMouseButton\r\nPTT=\r\n\r\n[QuickCastModes]\r\nattack=Off\r\n\r\n";
        let file = File::parse(text);
        assert_eq!(file.text(), text);
        assert_eq!(file.get("Hotkeys", "PTT"), Some(""));
    }
    #[test]
    fn dual_bindings_survive_reassignment_and_profile_reload() {
        let mut keys = Keys::nothing();
        keys.file = File::parse("[Hotkeys]\nCommandButton11=S,J\nCommandButton06=\nCommandButton12=H,K\nCameraCenter=Space,U\n");
        keys.understand();
        keys.change_binding("CommandButton11", 0, Combo::parse("S"));
        keys.change_binding("CommandButton12", 1, Combo::parse("Tab"));
        keys.change_binding("CameraCenter", 0, Combo::parse("U"));
        let mut loaded = Keys::nothing();
        loaded.file = File::parse(&keys.file.text());
        loaded.understand();
        let labels = |name: &str| loaded.combos[name].iter().map(Combo::words).collect::<Vec<_>>();
        assert_eq!(labels("CommandButton11"), ["S", "J"]);
        assert_eq!(labels("CommandButton12"), ["H", "Tab"]);
        assert_eq!(labels("CameraCenter"), ["U", "Space"]);
        assert!(labels("HeroLeaderPanel").is_empty());
    }
    #[test]
    fn combos_are_read_and_written() {
        for text in ["Q", "Control+Shift", "Alt+W", "BackMouseButton", "Shift+3", "Control", "Grave", "NumPad5", "Control+NumPadPlus"] {
            assert_eq!(Combo::parse(text).map(|combo| combo.words()).as_deref(), Some(text));
        }
        assert_ne!(Combo::parse("Control + NumPad4"), Combo::parse("Control+4"));
        assert_eq!(Combo::parse("Control+NumPad4").unwrap().label(), "Ctrl+Ц 4");
        assert!(WORDS.iter().enumerate().all(|(k, word)| WORDS[..k].iter().all(|other| other.0 != word.0 && other.1 != word.1)));
        assert_eq!(Combo::parse(""), None);
        let (q, own) = (Combo::parse("Q").unwrap(), Combo::parse("Alt+Q").unwrap());
        assert!(q.fits([false, false, true]) && !q.fits([true, false, false]) && !q.fits([false, true, false]) && own.fits([false, true, false]));
        assert!(ENTRIES.iter().all(|entry| entry.keys.is_empty() || entry.keys.split(',').all(|keys| Combo::parse(keys).is_some())));
        // `Control + Q` is no other way to say Q (0x6ed520 never tries a key without the modifiers that are down, but for the queue's)
        assert!(Combo::parse("Alt+LeftMouseButton").unwrap().fits([false, true, false]));
    }
    #[test]
    fn the_mouse_and_the_queue_are_as_the_set_says() {
        let mut keys = Keys::nothing();
        keys.understand();
        assert!(!keys.is_for_the_left_hand() && ENTRIES.iter().all(|entry| BUTTONS.iter().all(|button| button.0 != entry.name)));
        keys.file = File::parse("[Hotkeys]\nSelection=RightMouseButton\nSmartCommand=LeftMouseButton\n");
        keys.understand();
        assert!(keys.is_for_the_left_hand() && keys.combos[AIM] == [Combo::parse("LeftMouseButton").unwrap()] && keys.combos[MAP].len() == 2);
    }
    #[test]
    fn an_ability_is_cast_as_its_own_line_says() {
        let mut keys = Keys::nothing();
        keys.file = File::parse("[Settings]\nGlobalQuickCastMode=On\n[QuickCastModes]\nattack=OnUp\nRaynorRaynorsRaidersRedirect=Off\n");
        assert_eq!(["attack", "attack,Execute", "RaynorRaynorsRaidersRedirect", "MuradinStormBolt"].map(|ability| keys.cast(ability)), [Cast::OnUp, Cast::OnUp, Cast::Off, Cast::On]);
    }
    #[test]
    fn the_keys_of_a_person_come_before_the_others() {
        let mut keys = Keys::nothing();
        keys.understand();
        let of = |keys: &Keys, slot: &str| keys.of_the_slot(slot).map(|combo| combo.words()).unwrap_or_default();
        let all = |keys: &Keys| ["Ability1", "Ability2", "Trait", "Stop"].map(|slot| of(keys, slot));
        in_person(false);
        assert_eq!(all(&keys), ["Q", "W", "D", "S"]);
        in_person(true);
        assert_eq!(all(&keys), ["Q", "C", "V", ""]);
        in_person(false);
    }
}

// SPDX-License-Identifier: CPAL-1.0
// The contents of this file are subject to the Common Public Attribution License Version 1.0 (the
// "License"); you may not use this file except in compliance with the License. You may obtain a
// copy of the License at https://github.com/Onikri/TankField/blob/main/LICENSE. The License is
// based on the Mozilla Public License Version 1.1 but Sections 14 and 15 have been added to cover
// use of software over a computer network and provide for limited attribution for the Original
// Developer. In addition, Exhibit A has been modified to be consistent with Exhibit B.
// Software distributed under the License is distributed on an "AS IS" basis, WITHOUT WARRANTY OF
// ANY KIND, either express or implied. See the License for the specific language governing rights
// and limitations under the License.
// The Original Code is Tank Field (the original project code by Onikri).
// The Initial Developer of the Original Code is Onikri.
// All portions of the code written by Onikri are Copyright (c) 2026-2027 Onikri.
// All Rights Reserved.
