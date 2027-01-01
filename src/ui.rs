//! Vykreslování. Stůl se maluje po „pixelech“ z půlbloků (▀), takže má dvojnásobné
//! svislé rozlišení, a všechno ostatní se pokládá na něj.

use crate::ai::CHARACTERS;
use crate::app::{
    App, Cargo, Click, HUMAN, INTRO_CARDS, INTRO_GAP, INTRO_START, NAME_MAX, SEATS, Screen, Spot,
    Stage, Zone,
};
use crate::cards::Card;
use crate::game::{HANDS_PER_LEVEL, Label};
use crate::lang::{Lang, Text};
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use std::sync::atomic::{AtomicBool, Ordering};

type Rgb = (u8, u8, u8);

const NIGHT: Rgb = (13, 15, 22);
const PANEL: Rgb = (21, 25, 35);
const LINE: Rgb = (62, 72, 94);
const TEXT: Rgb = (222, 226, 235);
const MUTED: Rgb = (128, 138, 158);
const GOLD: Rgb = (250, 204, 92);
const RED: Rgb = (232, 84, 88);
const GREEN: Rgb = (104, 211, 145);
const BLUE: Rgb = (104, 168, 250);
const VIOLET: Rgb = (186, 134, 252);
const FELT: Rgb = (28, 122, 80);
const FELT_EDGE: Rgb = (9, 62, 43);
const WOOD: Rgb = (134, 80, 42);
const PAPER: Rgb = (246, 243, 234);

const SEAT_W: i32 = 24;
const SEAT_H: i32 = 4;

// ---------------------------------------------------------------- barvy

static TRUECOLOR: AtomicBool = AtomicBool::new(true);

/// Terminály bez 24bitových barev dostanou nejbližší odstíny z palety 256.
pub fn detect_colors() {
    let declared = std::env::var("COLORTERM").is_ok_and(|v| v == "truecolor" || v == "24bit");
    // Windows Terminal je umí, ale COLORTERM nenastavuje.
    let windows_terminal = std::env::var_os("WT_SESSION").is_some();
    TRUECOLOR.store(declared || windows_terminal, Ordering::Relaxed);
}

fn color((r, g, b): Rgb) -> Color {
    if TRUECOLOR.load(Ordering::Relaxed) {
        return Color::Rgb(r, g, b);
    }
    let cube = |v: u8| if v < 48 { 0 } else if v < 115 { 1 } else { (v - 35) / 40 };
    let level = |i: u8| if i == 0 { 0i32 } else { 55 + 40 * i as i32 };
    let (cr, cg, cb) = (cube(r), cube(g), cube(b));
    let error = |x: i32, y: i32, z: i32| {
        (r as i32 - x).pow(2) + (g as i32 - y).pow(2) + (b as i32 - z).pow(2)
    };
    let mean = (r as i32 + g as i32 + b as i32) / 3;
    let gray = ((mean - 3) / 10).clamp(0, 23);
    let gray_level = 8 + 10 * gray;
    if error(gray_level, gray_level, gray_level) < error(level(cr), level(cg), level(cb)) {
        Color::Indexed(232 + gray as u8)
    } else {
        Color::Indexed(16 + 36 * cr + 6 * cg + cb)
    }
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    (f(a.0, b.0), f(a.1, b.1), f(a.2, b.2))
}

/// Plynulé pulzování 0..1.
fn pulse(time: f64, speed: f64) -> f32 {
    ((time * speed).sin() * 0.5 + 0.5) as f32
}

fn seat_color(i: usize) -> Rgb {
    if i == HUMAN { GOLD } else { CHARACTERS[i - 1].color }
}

// ---------------------------------------------------------------- kreslicí plocha

/// Tenká vrstva nad bufferem: souřadnice smí být i mimo obrazovku.
struct Canvas<'a> {
    buf: &'a mut Buffer,
    /// Kam jde na právě kreslené obrazovce kliknout.
    zones: &'a mut Vec<Zone>,
    lang: Lang,
}

impl Canvas<'_> {
    fn cell(&mut self, x: i32, y: i32) -> Option<&mut ratatui::buffer::Cell> {
        if x < 0 || y < 0 {
            return None;
        }
        self.buf.cell_mut((x as u16, y as u16))
    }

    fn put(&mut self, x: i32, y: i32, ch: char, fg: Rgb, bg: Option<Rgb>) {
        if let Some(c) = self.cell(x, y) {
            c.set_char(ch).set_fg(color(fg));
            c.modifier = Modifier::empty();
            if let Some(bg) = bg {
                c.set_bg(color(bg));
            }
        }
    }

    /// Text; bez `bg` zůstane pod písmeny to, co tam bylo.
    fn text(&mut self, x: i32, y: i32, s: &str, fg: Rgb, bg: Option<Rgb>) -> i32 {
        let mut cx = x;
        for ch in s.chars() {
            self.put(cx, y, ch, fg, bg);
            cx += 1;
        }
        cx
    }

    fn bold(&mut self, x: i32, y: i32, s: &str, fg: Rgb, bg: Option<Rgb>) -> i32 {
        let end = self.text(x, y, s, fg, bg);
        for cx in x..end {
            if let Some(c) = self.cell(cx, y) {
                c.modifier = Modifier::BOLD;
            }
        }
        end
    }

    fn centered(&mut self, cx: i32, y: i32, s: &str, fg: Rgb, bg: Option<Rgb>) {
        self.bold(cx - len(s) / 2, y, s, fg, bg);
    }

    fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, bg: Rgb) {
        for cy in y..y + h {
            for cx in x..x + w {
                self.put(cx, cy, ' ', TEXT, Some(bg));
            }
        }
    }

    fn frame(&mut self, x: i32, y: i32, w: i32, h: i32, line: Rgb, bg: Rgb) {
        self.fill(x, y, w, h, bg);
        for cx in x + 1..x + w - 1 {
            self.put(cx, y, '─', line, None);
            self.put(cx, y + h - 1, '─', line, None);
        }
        for cy in y + 1..y + h - 1 {
            self.put(x, cy, '│', line, None);
            self.put(x + w - 1, cy, '│', line, None);
        }
        self.put(x, y, '╭', line, None);
        self.put(x + w - 1, y, '╮', line, None);
        self.put(x, y + h - 1, '╰', line, None);
        self.put(x + w - 1, y + h - 1, '╯', line, None);
    }

    /// Popisek na barevném podkladu; vrací x za ním.
    fn pill(&mut self, x: i32, y: i32, s: &str, fg: Rgb, bg: Rgb) -> i32 {
        self.bold(x, y, &format!(" {s} "), fg, Some(bg))
    }

    /// Kliknutí na řádek `y` od `x` po `end` (už bez něj) udělá `click`.
    fn clickable(&mut self, x: i32, end: i32, y: i32, click: Click) {
        let area = Rect::new(x as u16, y as u16, (end - x) as u16, 1);
        self.zones.push(Zone { area, click });
    }

    /// Klávesa s popiskem, na kterou jde i kliknout; vrací x za popiskem.
    fn button(&mut self, x: i32, y: i32, key: &str, what: &str, bg: Rgb, ink: Rgb) -> i32 {
        let end = self.pill(x, y, key, NIGHT, bg);
        let end = self.text(end + 1, y, what, ink, None);
        self.clickable(x, end, y, Click::Key(key_code(key)));
        end
    }
}

/// Klávesa podle toho, jak je napsaná na tlačítku.
fn key_code(key: &str) -> KeyCode {
    match key {
        "Enter" => KeyCode::Enter,
        "Esc" => KeyCode::Esc,
        _ => KeyCode::Char(key.chars().next().expect("klávesa má název")),
    }
}

fn len(s: &str) -> i32 {
    s.chars().count() as i32
}

// ---------------------------------------------------------------- karty a žetony

#[derive(Clone, Copy, PartialEq)]
enum Size {
    Small,
    Medium,
    Large,
}

impl Size {
    fn dims(self) -> (i32, i32) {
        match self {
            Size::Small => (4, 2),
            Size::Medium => (5, 4),
            Size::Large => (7, 5),
        }
    }
}

/// `open` je natočení při otáčení karty (1 = celá šířka), `dim` ztlumení.
fn draw_card(c: &mut Canvas, x: i32, y: i32, size: Size, face: Option<Card>, open: f32, dim: f32) {
    let (full, h) = size.dims();
    let w = ((full as f32 * open).round() as i32).clamp(1, full);
    let x = x + (full - w) / 2;
    let shade = |col: Rgb| mix(col, (18, 40, 34), dim);

    let Some(card) = face else {
        let (bg, ink) = (shade((44, 58, 138)), shade((112, 134, 226)));
        for r in 0..h {
            for k in 0..w {
                let ch = if (r + k) % 2 == 0 { '╱' } else { '╲' };
                c.put(x + k, y + r, ch, ink, Some(bg));
            }
        }
        return;
    };

    let paper = shade(PAPER);
    let ink = shade(if card.suit.is_red() { (206, 32, 48) } else { (26, 30, 42) });
    c.fill(x, y, w, h, paper);
    if w < full {
        return;
    }
    let corner = format!("{}{}", card.rank_str(), card.suit.symbol());
    c.bold(x, y, &corner, ink, None);
    c.bold(x + w - len(&corner), y + h - 1, &corner, ink, None);
    if size == Size::Large {
        let centre = match card.rank {
            11 => '♞',
            12 => '♛',
            13 => '♚',
            _ => card.suit.symbol(),
        };
        c.bold(x + 3, y + 2, &centre.to_string(), ink, None);
        if card.rank > 10 {
            let soft = mix(ink, paper, 0.55);
            c.text(x + 2, y + 1, "╭─╮", soft, None);
            c.put(x + 2, y + 2, '│', soft, None);
            c.put(x + 4, y + 2, '│', soft, None);
            c.text(x + 2, y + 3, "╰─╯", soft, None);
        }
    }
}

fn chips(amount: u32) -> Vec<Rgb> {
    const VALUES: [(u32, Rgb); 5] = [
        (1000, GOLD),
        (500, VIOLET),
        (100, BLUE),
        (50, RED),
        (1, (235, 235, 235)),
    ];
    let mut rest = amount;
    let mut out = Vec::new();
    for (value, col) in VALUES {
        while rest >= value && out.len() < 4 {
            out.push(col);
            if value == 1 {
                break;
            }
            rest -= value;
        }
    }
    out
}

fn draw_chips(c: &mut Canvas, cx: i32, y: i32, amount: u32) {
    let lang = c.lang;
    let stack = chips(amount);
    let label = lang.money_short(amount);
    let mut x = cx - (stack.len() as i32 + 1 + len(&label)) / 2;
    for col in stack {
        c.put(x, y, '●', col, None);
        x += 1;
    }
    c.bold(x + 1, y, &label, TEXT, None);
}

// ---------------------------------------------------------------- rozvržení

struct Layout {
    table: Rect,
    log: Option<Rect>,
    seats: [(i32, i32); SEATS],
    /// Levý horní roh karet hráče.
    hand: (i32, i32),
    board: (i32, i32),
    board_size: Size,
    centre: i32,
}

impl Layout {
    fn new(area: Rect) -> Self {
        let log_w = if area.width >= 116 { 34 } else { 0 };
        let table = Rect::new(area.x, area.y + 1, area.width - log_w, area.height - 4);
        let log = (log_w > 0).then(|| Rect::new(table.right(), table.y, log_w, table.height));

        // Na obřích monitorech stůl neroste donekonečna.
        let (w, h) = (table.width.min(150) as i32, table.height.min(46) as i32);
        let table = Rect::new(
            table.x + (table.width - w as u16) / 2,
            table.y + (table.height - h as u16) / 2,
            w as u16,
            h as u16,
        );
        let (x0, y0) = (table.x as i32, table.y as i32);
        let centre = x0 + w / 2;
        let roomy = h >= 26;
        let board_size = if w >= 92 && h >= 24 { Size::Large } else { Size::Medium };
        let (card_w, card_h) = board_size.dims();

        let corner_y = y0 + if roomy { 2 } else { 0 };
        let hand_y = y0 + h - 5 - roomy as i32;
        let free_top = corner_y + SEAT_H + 1;
        let free = hand_y - 1 - free_top;
        let board_y = free_top + (free - card_h - 2).max(0) / 2 + 1;
        let corner_x = x0 + (w - 80).max(0) / 8;
        let right = |x: i32| x0 + w - (x - x0) - SEAT_W;
        Layout {
            table,
            log,
            seats: [
                (centre - 4, hand_y),
                (x0, board_y),
                (corner_x, corner_y),
                (centre - SEAT_W / 2, y0),
                (right(corner_x), corner_y),
                (right(x0), board_y),
            ],
            hand: (centre - 20, hand_y),
            board: (centre - (card_w * 5 + 4) / 2, board_y),
            board_size,
            centre,
        }
    }

    fn pot(&self) -> (i32, i32) {
        (self.centre, self.board.1 - 1)
    }

    fn message_y(&self) -> i32 {
        self.board.1 + self.board_size.dims().1
    }

    fn bet(&self, i: usize) -> (i32, i32) {
        let (x, y) = self.seats[i];
        match i {
            HUMAN => (self.centre, y - 1),
            1 => (x + SEAT_W / 2 + 4, y + SEAT_H),
            5 => (x + SEAT_W / 2 - 4, y + SEAT_H),
            _ => (x + SEAT_W / 2, y + SEAT_H),
        }
    }

    fn hole(&self, i: usize, k: usize) -> (i32, i32) {
        if i == HUMAN {
            (self.hand.0 + k as i32 * 8, self.hand.1)
        } else {
            let (x, y) = self.seats[i];
            (x + 1 + k as i32 * 5, y + 1)
        }
    }

    fn spot(&self, s: Spot) -> (i32, i32) {
        match s {
            Spot::Deck => (self.centre, self.board.1 + 1),
            Spot::Hole(i, k) => self.hole(i, k),
            Spot::Seat(i) => (self.seats[i].0 + SEAT_W / 2, self.seats[i].1 + 1),
            Spot::Bet(i) => self.bet(i),
            Spot::Pot => self.pot(),
        }
    }
}

// ---------------------------------------------------------------- obrazovky

/// Do `zones` zapíše, kam jde na nakreslené obrazovce kliknout.
pub fn draw(frame: &mut Frame, app: &App, zones: &mut Vec<Zone>) {
    let area = frame.area();
    let lang = app.lang;
    zones.clear();
    let mut canvas = Canvas { buf: frame.buffer_mut(), zones, lang };
    let c = &mut canvas;
    let (w, h) = (area.width as i32, area.height as i32);
    c.fill(0, 0, w, h, NIGHT);
    if w < 80 || h < 24 {
        c.centered(w / 2, h / 2 - 1, lang.tr("♠ Zvětši okno ♥", "♠ Enlarge the window ♥"), GOLD, None);
        c.centered(w / 2, h / 2 + 1, &format!("{w}×{h}, {} 80×24", lang.tr("potřeba", "need")), MUTED, None);
        return;
    }
    match app.screen {
        Screen::Title | Screen::Name => draw_title(c, app, w, h),
        Screen::Table => draw_table_screen(c, app, area),
        Screen::Over { place } => draw_over(c, app, w, h, place),
    }
    if app.help {
        draw_help(c, w, h);
        // Zavře ji kliknutí kamkoliv.
        c.zones.clear();
        c.zones.push(Zone { area, click: Click::Key(KeyCode::Esc) });
    }
    if app.quitting {
        // Na to, co je pod dialogem, kliknout nejde.
        c.zones.clear();
        let (x, y) = (w / 2 - 19, h / 2 - 2);
        c.frame(x, y, 38, 5, GOLD, PANEL);
        c.centered(w / 2, y + 1, lang.tr("Opravdu odejít od stolu?", "Really leave the table?"), TEXT, None);
        c.button(x + 4, y + 3, "Enter", lang.tr("odejít", "leave"), GOLD, TEXT);
        c.button(x + 21, y + 3, "Esc", lang.tr("zůstat", "stay"), MUTED, TEXT);
    }
}

/// Pomalu padající karetní symboly na pozadí.
fn draw_rain(c: &mut Canvas, time: f64, w: i32, h: i32) {
    for i in 0..(w * h / 45) as u64 {
        let hash = i.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 20;
        let x = (hash % w as u64) as i32;
        let speed = 1.2 + (hash >> 12 & 7) as f64 * 0.45;
        let offset = (hash >> 16 & 1023) as f64;
        let y = ((time * speed + offset) % (h as f64 + 4.0)) as i32 - 2;
        let suit = ['♠', '♥', '♦', '♣'][(hash >> 4 & 3) as usize];
        let base = if matches!(suit, '♥' | '♦') { (120, 34, 48) } else { (48, 58, 84) };
        c.put(x, y, suit, mix(NIGHT, base, 0.35 + speed as f32 * 0.12), None);
    }
}

fn draw_name_prompt(c: &mut Canvas, app: &App, cx: i32, y: i32) {
    let lang = c.lang;
    let (bw, bh) = (44, 9);
    let x = cx - bw / 2;
    c.frame(x, y, bw, bh, GOLD, PANEL);
    c.centered(cx, y + 2, lang.tr("Jak ti máme u stolu říkat?", "What should we call you?"), TEXT, None);

    let max = NAME_MAX as i32;
    let field = cx - (max + 3) / 2;
    c.fill(field, y + 4, max + 3, 1, (38, 45, 62));
    let end = c.bold(field + 1, y + 4, &app.name, GOLD, None);
    if app.time % 1.0 < 0.55 {
        c.put(end, y + 4, '▏', TEXT, None);
    }
    let used = len(&app.name);
    let count = format!("{used}/{max}");
    c.text(field + max + 4, y + 4, &count, if used == max { RED } else { MUTED }, None);

    c.button(x + 7, y + 6, "Enter", lang.tr("hrát", "play"), GOLD, TEXT);
    c.button(x + 27, y + 6, "Esc", lang.tr("zpět", "back"), MUTED, TEXT);
}

/// Název po znacích: šířka v pixelech a sedm řádků, jeden na bajt (bity zprava).
const LOGO: [(i32, [u8; 7]); 12] = [
    (5, LETTER_T),
    (5, LETTER_E),
    (5, LETTER_R),
    (5, LETTER_M),
    (1, [0; 7]), // mezera
    (5, LETTER_H),
    (5, LETTER_O),
    (5, LETTER_L),
    (5, LETTER_D),
    (2, [0b11, 0b11, 0b01, 0b10, 0, 0, 0]), // apostrof
    (5, LETTER_E),
    (5, LETTER_M),
];
const LETTER_T: [u8; 7] = [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100];
const LETTER_E: [u8; 7] = [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111];
const LETTER_R: [u8; 7] = [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001];
const LETTER_M: [u8; 7] = [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001];
const LETTER_H: [u8; 7] = [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001];
const LETTER_O: [u8; 7] = [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110];
const LETTER_L: [u8; 7] = [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111];
const LETTER_D: [u8; 7] = [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110];

/// Mezi znaky je jeden pixel na stín a jeden prázdný.
const LOGO_GAP: i32 = 2;
const LOGO_W: i32 = {
    let (mut width, mut i) = (0, 0);
    while i < LOGO.len() {
        width += LOGO[i].0 + LOGO_GAP;
        i += 1;
    }
    width - 1 // za posledním písmenem zbývá jen stín
};

fn logo_pixel(x: i32, y: i32) -> bool {
    if x < 0 || !(0..7).contains(&y) {
        return false;
    }
    let mut left = x;
    for (width, rows) in LOGO {
        if left < width {
            return rows[y as usize] >> (width - 1 - left) & 1 == 1;
        }
        left -= width + LOGO_GAP;
        if left < 0 {
            return false;
        }
    }
    false
}

fn draw_logo(c: &mut Canvas, x0: i32, y0: i32, time: f64) {
    let shine = (time * 28.0) % 130.0;
    let pixel = |x: i32, y: i32| -> Option<Rgb> {
        if logo_pixel(x, y) {
            let base = mix((255, 226, 130), (214, 120, 48), y as f32 / 6.0);
            let gleam = 1.0 - ((x as f64 + y as f64 - shine).abs() / 4.0).min(1.0);
            Some(mix(base, (255, 255, 255), gleam as f32))
        } else if logo_pixel(x - 1, y - 1) {
            Some((54, 34, 28)) // stín
        } else {
            None
        }
    };
    for row in 0..4 {
        for x in 0..LOGO_W {
            let (top, bottom) = (pixel(x, row * 2), pixel(x, row * 2 + 1));
            if top.is_some() || bottom.is_some() {
                c.put(x0 + x, y0 + row, '▀', top.unwrap_or(NIGHT), Some(bottom.unwrap_or(NIGHT)));
            }
        }
    }
}

fn draw_title(c: &mut Canvas, app: &App, w: i32, h: i32) {
    let lang = c.lang;
    draw_rain(c, app.time, w, h);
    let cx = w / 2;
    let top = (h - 22) / 2;

    let logo = cx - LOGO_W / 2;
    draw_logo(c, logo, top + 1, app.time);
    // Verze končí pod pravým okrajem posledního písmene, stín se nepočítá.
    let version = concat!("v", env!("CARGO_PKG_VERSION"));
    c.text(logo + LOGO_W - 1 - len(version), top + 5, version, MUTED, None);
    c.centered(cx, top + 6, "T E X A S   H O L D ' E M", MUTED, None);
    if app.screen == Screen::Name {
        return draw_name_prompt(c, app, cx, top + 9);
    }

    // Královská postupka, která se po spuštění postupně otočí.
    for k in 0..INTRO_CARDS as i32 {
        let turn = app.time - INTRO_START - k as f64 * INTRO_GAP;
        let t = (turn / 0.35).clamp(0.0, 1.0) as f32;
        let suit = crate::cards::Suit::Hearts;
        let face = (t > 0.5).then(|| Card::new(10 + k as u8, suit));
        draw_card(c, cx - 19 + k * 8, top + 8, Size::Large, face, (t * 2.0 - 1.0).abs(), 0.0);
    }

    for (i, ch) in CHARACTERS.iter().enumerate() {
        let y = top + 14 + i as i32;
        let x = c.bold(cx - 25, y, &face(i + 1, Mood::Idle, app.time), ch.color, Some(NIGHT));
        c.bold(x, y, &format!(" {:<7}", lang.of(ch.name)), ch.color, Some(NIGHT));
        c.text(x + 8, y, &format!("{:<37}", lang.of(ch.bio)), MUTED, Some(NIGHT));
    }

    let glow = mix((150, 116, 44), GOLD, pulse(app.time, 3.5));
    let y = top + 20;
    draw_keys(c, cx, y, glow, Some(NIGHT), &[
        ("Enter", lang.tr("usednout ke stolu", "take a seat")),
        ("H", lang.tr("nápověda", "help")),
        ("L", lang.other().name()),
        ("Q", lang.tr("konec", "quit")),
    ]);
}

/// Vystředěný řádek kláves s popisky, první je zvýrazněná.
fn draw_keys(c: &mut Canvas, cx: i32, y: i32, main: Rgb, bg: Option<Rgb>, keys: &[(&str, &str)]) {
    let width: i32 = keys.iter().map(|(k, what)| len(k) + len(what) + 5).sum();
    let mut x = cx - (width - 2) / 2;
    for (i, (k, what)) in keys.iter().enumerate() {
        let first = i == 0;
        let start = x;
        x = c.pill(x, y, k, NIGHT, if first { main } else { MUTED });
        x = c.text(x, y, &format!(" {what}  "), if first { TEXT } else { MUTED }, bg);
        c.clickable(start, x - 2, y, Click::Key(key_code(k)));
    }
}

const TROPHY: [&str; 9] = [
    " ___________ ",
    "'._==_==_=_.'",
    ".-\\:      /-.",
    "| (|:.     |) |",
    "'-|:.     |-'",
    "  \\::.    /  ",
    "   '::. .'   ",
    "     ) (     ",
    "   _.' '._   ",
];

fn draw_over(c: &mut Canvas, app: &App, w: i32, h: i32, place: usize) {
    let lang = c.lang;
    draw_rain(c, app.time, w, h);
    let cx = w / 2;
    let y = h / 2 - 9;
    c.frame(cx - 26, y, 52, 18, if place == 1 { GOLD } else { LINE }, PANEL);
    if place == 1 {
        for (r, line) in TROPHY.iter().enumerate() {
            let col = mix(GOLD, (255, 255, 255), pulse(app.time * 1.0 - r as f64 * 0.3, 3.0) * 0.5);
            c.centered(cx, y + 1 + r as i32, line, col, None);
        }
        c.centered(cx, y + 11, lang.tr("VÍTĚZSTVÍ! Celý stůl je tvůj.", "VICTORY! The whole table is yours."), GOLD, None);
    } else {
        c.centered(cx, y + 3, "┌───────────┐", MUTED, None);
        c.centered(cx, y + 4, "│  (x_x)    │", MUTED, None);
        c.centered(cx, y + 5, "│    $0     │", MUTED, None);
        c.centered(cx, y + 6, "└───────────┘", MUTED, None);
        c.centered(cx, y + 8, lang.tr("Žetony došly", "Out of chips"), RED, None);
        let players = app.setup.opponents + 1;
        let text = lang.tr(
            format!("Konečné umístění: {place}. místo z {players}"),
            format!("You finished number {place} of {players}"),
        );
        c.centered(cx, y + 11, &text, TEXT, None);
    }
    let stats = format!(
        "{}: {}   {}: {}",
        lang.tr("Odehráno her", "Hands played"),
        app.game.hand_no,
        lang.tr("Největší výhra", "Biggest win"),
        lang.money(app.biggest_win)
    );
    c.centered(cx, y + 13, &stats, MUTED, None);
    draw_keys(c, cx, y + 15, GOLD, None, &[
        ("Enter", lang.tr("nová hra", "new game")),
        ("Q", lang.tr("konec", "quit")),
    ]);
}

fn draw_help(c: &mut Canvas, w: i32, h: i32) {
    let lang = c.lang;
    const HANDS: [(Text, &str); 10] = [
        (("Královská postupka", "Royal flush"), "10♥ J♥ Q♥ K♥ A♥"),
        (("Čistá postupka", "Straight flush"), "5♠ 6♠ 7♠ 8♠ 9♠"),
        (("Čtveřice", "Four of a kind"), "K♠ K♥ K♦ K♣ 2♠"),
        (("Full house", "Full house"), "Q♠ Q♥ Q♦ 7♣ 7♠"),
        (("Barva", "Flush"), "2♦ 6♦ 9♦ J♦ A♦"),
        (("Postupka", "Straight"), "4♠ 5♥ 6♣ 7♦ 8♠"),
        (("Trojice", "Three of a kind"), "9♠ 9♥ 9♦ 3♣ A♠"),
        (("Dva páry", "Two pair"), "J♠ J♦ 4♥ 4♣ K♠"),
        (("Pár", "Pair"), "A♥ A♣ 8♠ 5♦ 2♣"),
        (("Vysoká karta", "High card"), "A♠ J♦ 8♣ 6♥ 3♠"),
    ];
    const KEYS: [(&str, Text); 10] = [
        ("F", ("složit karty", "fold")),
        ("C", ("check / dorovnat", "check / call")),
        ("R", ("navýšit", "raise")),
        ("I", ("all-in", "all-in")),
        ("← → ↑ ↓", ("částka navýšení, i WASD", "raise amount, or WASD")),
        ("1 2 3 4", ("½, ¾, celý pot, all-in", "½, ¾, full pot, all-in")),
        ("T", ("nápověda šancí", "win chance hint")),
        ("P", ("rychlost hry", "game speed")),
        ("M", ("zvuk", "sound")),
        ("Q", ("konec", "quit")),
    ];
    let (bw, bh) = (76, 18);
    let (x, y) = ((w - bw) / 2, (h - bh) / 2);
    c.frame(x, y, bw, bh, GOLD, PANEL);
    c.centered(x + bw / 2, y, lang.tr(" NÁPOVĚDA ", " HELP "), GOLD, None);
    c.bold(x + 3, y + 2, lang.tr("Kombinace od nejsilnější", "Hands, strongest first"), GOLD, None);
    for (i, (name, cards)) in HANDS.iter().enumerate() {
        let row = y + 4 + i as i32;
        c.text(x + 3, row, lang.of(*name), TEXT, None);
        let mut cx = x + 22;
        for card in cards.split(' ') {
            let red = card.contains(['♥', '♦']);
            cx = c.text(cx, row, card, if red { RED } else { TEXT }, None) + 1;
        }
    }
    c.bold(x + 42, y + 2, lang.tr("Ovládání", "Controls"), GOLD, None);
    for (i, (key, what)) in KEYS.iter().enumerate() {
        let row = y + 4 + i as i32;
        c.bold(x + 42, row, key, GOLD, None);
        c.text(x + 51, row, lang.of(*what), TEXT, None);
    }
    let note = lang.tr(
        format!("Blindy rostou každých {HANDS_PER_LEVEL} her. Vyhrává, komu zbydou všechny žetony."),
        format!("Blinds go up every {HANDS_PER_LEVEL} hands. Whoever ends up with all the chips wins."),
    );
    c.text(x + 3, y + 15, &note, MUTED, None);
    c.centered(x + bw / 2, y + bh - 1, lang.tr(" zavře libovolná klávesa nebo kliknutí ", " any key or click closes "), MUTED, None);
}

// ---------------------------------------------------------------- stůl

fn draw_table_screen(c: &mut Canvas, app: &App, area: Rect) {
    let l = Layout::new(area);
    draw_header(c, app, area.width as i32);
    draw_felt(c, app, l.table);
    draw_board(c, app, &l);
    // Žetony létají pod rámečky hráčů, karty nad nimi.
    draw_flights(c, app, &l, false);
    for i in 0..SEATS {
        draw_seat(c, app, &l, i);
    }
    draw_human_cards(c, app, &l);
    for (i, bet) in app.game.bets() {
        // Dokud žetony letí, na místě ještě neleží.
        if !app.flights.iter().any(|f| f.to == Spot::Bet(i)) {
            let (x, y) = l.bet(i);
            draw_chips(c, x, y, bet);
        }
    }
    draw_flights(c, app, &l, true);
    if let Some(log) = l.log {
        draw_log(c, app, log);
    }
    draw_footer(c, app, area);
}

/// Blind do horní lišty: od deseti tisíc zkráceně, třeba 15K.
fn short(n: u32) -> String {
    if n >= 10_000 && n.is_multiple_of(1000) { format!("{}K", n / 1000) } else { n.to_string() }
}

fn draw_header(c: &mut Canvas, app: &App, w: i32) {
    let lang = c.lang;
    let g = &app.game;
    c.fill(0, 0, w, 1, PANEL);
    let x = c.bold(1, 0, "♠", TEXT, None);
    let x = c.bold(x, 0, "♥", RED, None);
    let x = c.bold(x, 0, "♣", TEXT, None);
    let x = c.bold(x, 0, "♦", RED, None);
    let title_end = c.bold(x + 1, 0, "TERM HOLD'EM", GOLD, None);
    let left = HANDS_PER_LEVEL - (g.hand_no - 1) % HANDS_PER_LEVEL;
    let mut info = format!(
        "{} {}  │  {} {}/{}  │  {} {}  │  {} {}×",
        lang.tr("Hra", "Hand"),
        g.hand_no,
        lang.tr("Blindy", "Blinds"),
        short(g.small_blind),
        short(g.big_blind),
        lang.tr("Do zvýšení", "Next level in"),
        left,
        lang.tr("Rychlost", "Speed"),
        app.speed
    );
    // Vysoké blindy by v úzkém okně přepsaly název hry.
    if w - len(&info) - 1 < title_end + 2 {
        info = info.replace("  │  ", " │ ");
    }
    c.text(w - len(&info) - 1, 0, &info, MUTED, None);
}

fn draw_felt(c: &mut Canvas, app: &App, t: Rect) {
    let (cx, cy) = (t.x as f32 + t.width as f32 / 2.0, (t.y as f32 + t.height as f32 / 2.0) * 2.0);
    let (rx, ry) = (t.width as f32 / 2.0 - 3.0, t.height as f32 - 2.0);
    let party = app.stage == Stage::HandOver && app.game.wins.iter().any(|w| w.player == HUMAN);

    let pixel = |px: f32, py: f32| -> Rgb {
        let (dx, dy) = ((px - cx) / rx, (py - cy) / ry);
        let d = (dx.abs().powf(2.7) + dy.abs().powf(2.7)).powf(1.0 / 2.7);
        // Vzdálenost od okraje zhruba v pixelech, ať je obruba všude stejně široká.
        let edge = (1.0 - d) * ry;
        if edge < 0.0 {
            return mix((5, 6, 9), NIGHT, -edge / 3.0);
        }
        if edge < 2.6 {
            let light = 0.5 - dy * 0.35 + (edge - 1.3).abs() * -0.18;
            let wood = mix((66, 36, 20), (190, 124, 70), light);
            if party {
                // Po výhře běží po obrubě světýlka.
                let angle = dy.atan2(dx) * 9.0 - app.time as f32 * 5.0;
                return mix(wood, GOLD, (angle.sin() * 1.6 - 0.4).clamp(0.0, 1.0));
            }
            return mix(wood, WOOD, 0.3);
        }
        if edge < 4.0 {
            return mix((6, 38, 27), FELT_EDGE, (edge - 2.6) / 1.4);
        }
        let weave = ((px as i32 * 7 + py as i32 * 13) % 5) as f32 * 0.008;
        mix(FELT, FELT_EDGE, d.powi(2) * 0.95 + weave)
    };

    for y in t.top()..t.bottom() {
        for x in t.left()..t.right() {
            let px = x as f32 + 0.5;
            let top = pixel(px, y as f32 * 2.0 + 0.5);
            let bottom = pixel(px, y as f32 * 2.0 + 1.5);
            c.put(x as i32, y as i32, '▀', top, Some(bottom));
        }
    }
}

fn draw_board(c: &mut Canvas, app: &App, l: &Layout) {
    let lang = c.lang;
    let g = &app.game;
    let (w, h) = l.board_size.dims();
    let (bx, by) = l.board;
    for k in 0..5 {
        let x = bx + k as i32 * (w + 1);
        let dealt = g.board.get(k).zip(app.board_at.get(k));
        let Some((&card, at)) = dealt.filter(|(_, at)| app.clock >= **at) else {
            // Prázdné místo pro kartu, jen náznak v plátně.
            c.fill(x, by, w, h, (20, 100, 66));
            continue;
        };
        let t = (((app.clock - at) / 0.35) as f32).min(1.0);
        let highlight = app.winning_cards.is_empty() || app.winning_cards.contains(&card);
        let dim = if highlight { 0.0 } else { 0.6 };
        draw_card(c, x, by, l.board_size, (t > 0.5).then_some(card), (t * 2.0 - 1.0).abs(), dim);
    }

    let (px, py) = l.pot();
    if g.pot > 0 {
        let label = format!("POT {}", lang.money_short(g.pot));
        let stack = chips(g.pot);
        let mut x = px - (len(&label) + 3 + stack.len() as i32) / 2;
        for col in stack {
            c.put(x, py, '●', col, None);
            x += 1;
        }
        c.pill(x + 1, py, &label, GOLD, (10, 48, 34));
    }

    if app.stage == Stage::HandOver {
        let names = |i: usize| g.players[i].name.as_str();
        let text = match g.wins.as_slice() {
            [w] => {
                let how = w.score.map(|s| format!(" · {}", s.detail(lang))).unwrap_or_default();
                format!("{} {} {}{how}", names(w.player), lang.tr("bere", "wins"), lang.money(w.amount))
            }
            wins => {
                let parts: Vec<String> = wins
                    .iter()
                    .map(|w| format!("{} {}", names(w.player), lang.money(w.amount)))
                    .collect();
                format!("{}: {}", lang.tr("Pot se dělí", "Split pot"), parts.join(", "))
            }
        };
        let glow = mix((206, 158, 58), GOLD, pulse(app.time, 5.0));
        let text = format!(" ★ {text} ★ ");
        c.centered(l.centre, l.message_y(), &text, (36, 24, 8), Some(glow));
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mood {
    Idle,
    Thinking,
    Folded,
    Happy,
    Sad,
    AllIn,
}

/// Obličej o pěti znacích; oči podle nálady, tvar hlavy podle postavy.
fn face(i: usize, mood: Mood, time: f64) -> String {
    let (left, right, eyes) = [
        ('(', ')', "••"),
        ('(', ')', "oo"),
        ('{', '}', "¬¬"),
        ('[', ']', "°°"),
        ('<', '>', "••"),
        ('|', '|', "■■"),
    ][i];
    let blink = (time + i as f64 * 1.7) % 4.3 < 0.15;
    let (eyes, mouth) = match mood {
        Mood::Idle if blink => ("--", '_'),
        Mood::Idle => (eyes, '_'),
        Mood::Thinking => (if (time * 2.0) as i64 % 2 == 0 { "oO" } else { "Oo" }, '.'),
        Mood::Folded => ("--", '_'),
        Mood::Happy => ("^^", if (time * 4.0) as i64 % 2 == 0 { 'o' } else { 'v' }),
        Mood::Sad => ("TT", '_'),
        Mood::AllIn => ("$$", 'o'),
    };
    let mut e = eyes.chars();
    let (a, b) = (e.next().unwrap_or('o'), e.next().unwrap_or('o'));
    format!("{left}{a}{mouth}{b}{right}")
}

fn draw_seat(c: &mut Canvas, app: &App, l: &Layout, i: usize) {
    let lang = c.lang;
    let g = &app.game;
    let p = &g.players[i];
    // Vyřazený hráč dohraje svou poslední hru a pak od stolu zmizí.
    if p.is_out() {
        return;
    }
    let (x, y) = l.seats[i];
    let human = i == HUMAN;
    let h = if human { 5 } else { SEAT_H };
    let over = app.stage == Stage::HandOver;
    let winner = over && g.wins.iter().any(|w| w.player == i);
    let active = app.thinking() == Some(i) || (human && app.human_turn());
    let faded = p.folded && !winner;

    let own = seat_color(i);
    let border = if winner {
        mix(GOLD, (255, 255, 255), pulse(app.time, 8.0) * 0.6)
    } else if active {
        mix(LINE, own, 0.4 + 0.6 * pulse(app.time, 6.0))
    } else if faded {
        (40, 46, 60)
    } else {
        LINE
    };
    let bg = if winner { (44, 38, 24) } else { PANEL };
    c.frame(x, y, SEAT_W, h, border, bg);

    let mood = if winner {
        Mood::Happy
    } else if p.folded {
        Mood::Folded
    } else if over {
        Mood::Sad
    } else if matches!(p.label, Some(Label::AllIn(_))) || (p.in_hand() && p.stack == 0) {
        Mood::AllIn
    } else if active {
        Mood::Thinking
    } else {
        Mood::Idle
    };
    let fade = |col: Rgb| if faded { mix(col, PANEL, 0.6) } else { col };

    // Obsah: vlevo karty (jen soupeři), vpravo jméno a žetony.
    let tx = if human { x + 2 } else { x + 11 };
    let nx = c.bold(tx, y + 1, &face(i, mood, app.time), fade(own), None);
    c.bold(nx + 1, y + 1, &p.name, fade(TEXT), None);
    c.bold(tx, y + 2, &lang.money(p.stack), fade(GOLD), None);

    let badge = if i == g.button {
        Some(("D", (30, 30, 36), PAPER))
    } else if i == g.small_blind_seat {
        Some(("SB", TEXT, (52, 84, 140)))
    } else if i == g.big_blind_seat {
        Some(("BB", TEXT, (134, 58, 92)))
    } else {
        None
    };
    if let Some((s, fg, bg)) = badge {
        c.bold(x + SEAT_W - 1 - len(s) - 1, y + 2, s, fade(fg), Some(fade(bg)));
    }

    if !human {
        for k in 0..2 {
            let (cx, cy) = l.hole(i, k);
            let Some(card) = p.hole.map(|h| h[k]) else { continue };
            if p.folded || app.clock < app.hole_at[i][k] {
                continue;
            }
            let shown = app.revealed[i].then_some(card);
            let loser = over && shown.is_some() && !app.winning_cards.contains(&card);
            draw_card(c, cx, cy, Size::Small, shown, 1.0, if loser { 0.55 } else { 0.0 });
        }
    } else if p.in_hand() && app.clock >= app.hole_at[HUMAN][1] + 0.35 {
        if let Some(score) = g.score(HUMAN) {
            c.text(x + 2, y + 3, &score.describe(lang), BLUE, None);
        }
    } else if p.folded {
        c.text(x + 2, y + 3, lang.tr("složeno", "folded"), MUTED, None);
    }

    // Poslední akce ve spodní hraně rámečku.
    let (text, fg, bg) = if active && !human {
        let dots = ".".repeat(1 + (app.time * 3.0) as usize % 3);
        (format!("{}{dots:<3}", lang.tr("přemýšlí", "thinking")), own, PANEL)
    } else {
        match p.label {
            Some(Label::Fold) => ("FOLD".into(), MUTED, PANEL),
            Some(Label::Check) => ("CHECK".into(), NIGHT, (150, 162, 184)),
            Some(Label::Call(n)) => (format!("CALL {}", lang.money(n)), NIGHT, GREEN),
            Some(Label::Bet(n)) => (format!("BET {}", lang.money(n)), NIGHT, GOLD),
            Some(Label::Raise(n)) => (format!("RAISE {}", lang.money(n)), NIGHT, (250, 160, 82)),
            Some(Label::AllIn(n)) => (format!("ALL-IN {}", lang.money(n)), TEXT, (200, 48, 60)),
            None => (String::new(), TEXT, PANEL),
        }
    };
    if !text.is_empty() {
        c.pill(x + (SEAT_W - len(&text) - 2) / 2, y + h - 1, &text, fg, bg);
    }

    // Hláška v horní hraně.
    if let Some((line, _)) = app.bubbles[i] {
        let line = lang.of(line);
        c.bold(x + (SEAT_W - len(line) - 2) / 2, y, &format!(" {line} "), NIGHT, Some(own));
    }
}

fn draw_human_cards(c: &mut Canvas, app: &App, l: &Layout) {
    let p = &app.game.players[HUMAN];
    let Some(hole) = p.hole else { return };
    for (k, card) in hole.into_iter().enumerate() {
        let t = ((app.clock - app.hole_at[HUMAN][k]) / 0.35) as f32;
        if t < 0.0 {
            continue;
        }
        let t = t.min(1.0);
        let over = !app.winning_cards.is_empty() && !app.winning_cards.contains(&card);
        let dim = if p.folded { 0.7 } else if over { 0.55 } else { 0.0 };
        let (x, y) = l.hole(HUMAN, k);
        draw_card(c, x, y, Size::Large, (t > 0.5).then_some(card), (t * 2.0 - 1.0).abs(), dim);
    }
}

fn draw_flights(c: &mut Canvas, app: &App, l: &Layout, cards: bool) {
    for f in &app.flights {
        let t = (app.clock - f.start) / f.duration;
        if t < 0.0 || matches!(f.cargo, Cargo::Card) != cards {
            continue;
        }
        let ease = 1.0 - (1.0 - t.min(1.0)).powi(3);
        let (a, b) = (l.spot(f.from), l.spot(f.to));
        let lerp = |p: i32, q: i32| (p as f64 + (q - p) as f64 * ease).round() as i32;
        let (x, y) = (lerp(a.0, b.0), lerp(a.1, b.1));
        match f.cargo {
            Cargo::Card => draw_card(c, x, y, Size::Small, None, 1.0, 0.0),
            Cargo::Chips(n) => draw_chips(c, x, y, n),
        }
    }
}

fn draw_log(c: &mut Canvas, app: &App, r: Rect) {
    let lang = c.lang;
    let (x, y, w, h) = (r.x as i32, r.y as i32, r.width as i32, r.height as i32);
    c.frame(x, y, w, h, LINE, PANEL);
    c.centered(x + w / 2, y, lang.tr(" PRŮBĚH HRY ", " HAND HISTORY "), MUTED, None);

    // Dlouhé řádky se lámou po slovech, vykresluje se odspodu.
    let width = w - 4;
    let mut row = y + h - 2;
    for (age, line) in app.log.iter().rev().enumerate() {
        let name = line.who.map(|i| app.game.players[i].name.as_str()).unwrap_or("");
        let text = line.event.text(lang);
        let full = if name.is_empty() { text } else { format!("{name} {text}") };
        let mut lines: Vec<String> = vec![String::new()];
        for word in full.split(' ') {
            let current = lines.last_mut().expect("vždy aspoň jeden řádek");
            if !current.is_empty() && len(current) + 1 + len(word) > width {
                lines.push(format!("  {word}"));
            } else {
                if !current.is_empty() {
                    current.push(' ');
                }
                current.push_str(word);
            }
        }
        if row - (lines.len() as i32) < y {
            break;
        }
        let fade = (age as f32 / h as f32 * 0.7).min(0.6);
        let base = if line.who.is_some() { TEXT } else { MUTED };
        row -= lines.len() as i32;
        for (k, s) in lines.iter().enumerate() {
            c.text(x + 2, row + 1 + k as i32, s, mix(base, PANEL, fade), None);
        }
        if let Some(i) = line.who {
            c.bold(x + 2, row + 1, name, mix(seat_color(i), PANEL, fade), None);
        }
    }
}

// ---------------------------------------------------------------- ovládání

const ARROWS: &str = "←→↑↓";

fn draw_footer(c: &mut Canvas, app: &App, area: Rect) {
    let lang = c.lang;
    let (w, y) = (area.width as i32, area.height as i32 - 3);
    c.fill(0, y, w, 3, PANEL);
    let g = &app.game;

    let mut x = 2;
    let mut key = |c: &mut Canvas, k: &str, what: &str, bg: Rgb, on: bool| {
        let (fg, bg, ink) = if on { (NIGHT, bg, TEXT) } else { (PANEL, LINE, LINE) };
        let start = x;
        x = c.pill(x, y + 1, k, fg, bg);
        x = c.text(x + 1, y + 1, what, ink, None);
        if k == ARROWS {
            // Každá šipka je tlačítko sama pro sebe.
            let codes = [KeyCode::Left, KeyCode::Right, KeyCode::Up, KeyCode::Down];
            for (at, code) in (start + 1..).zip(codes) {
                c.clickable(at, at + 1, y + 1, Click::Key(code));
            }
        } else if on {
            c.clickable(start, x, y + 1, Click::Key(key_code(k)));
        }
        x += 2;
    };

    if app.stage == Stage::HandOver {
        let last = g.players[HUMAN].stack == 0 || g.alive() == 1;
        let what = if last { lang.tr("zobrazit výsledek", "show the result") } else { lang.tr("další hra", "next hand") };
        key(c, "Enter", what, mix((170, 134, 56), GOLD, pulse(app.time, 4.0)), true);
    } else if app.human_turn() {
        let legal = app.legal();
        if let Some(to) = app.raise {
            draw_slider(c, app, y, to);
            key(c, "Enter", lang.tr("vsadit", "bet"), GOLD, true);
            key(c, ARROWS, lang.tr("částka", "amount"), BLUE, true);
            key(c, "1", "½", VIOLET, true);
            key(c, "2", "¾", VIOLET, true);
            key(c, "3", "pot", VIOLET, true);
            key(c, "4", "all-in", RED, true);
            key(c, "Esc", lang.tr("zpět", "back"), MUTED, true);
        } else {
            let call = legal.to_call;
            let stack = g.players[HUMAN].stack;
            let call_text = if call == 0 {
                "check".to_string()
            } else if call == stack {
                format!("{} {}", lang.tr("dorovnat all-in", "call all-in"), lang.money(call))
            } else {
                format!("{} {}", lang.tr("dorovnat", "call"), lang.money(call))
            };
            let raise_text = if g.current_bet == 0 { lang.tr("vsadit", "bet") } else { lang.tr("navýšit", "raise") };
            key(c, "F", lang.tr("složit", "fold"), RED, call > 0);
            key(c, "C", &call_text, GREEN, true);
            key(c, "R", raise_text, GOLD, legal.can_raise);
            key(c, "I", "all-in", VIOLET, legal.can_raise);
            c.bold(2, y, lang.tr("Jsi na tahu", "Your turn"), mix(MUTED, GOLD, pulse(app.time, 5.0)), None);
            if app.hints {
                draw_hint(c, app, 15, y);
            }
        }
    } else {
        let text = match (app.thinking(), g.players[HUMAN].folded) {
            (Some(i), _) => format!("{} {}", g.players[i].name, lang.tr("je na tahu…", "is to act…")),
            (None, true) => {
                lang.tr("Karty složeny, hra se dohrává…", "You folded, playing out the hand…").into()
            },
            _ => String::new(),
        };
        c.text(2, y + 1, &text, MUTED, None);
    }

    let mut hx = 2;
    let tips = if app.hints { lang.tr("šance zap.", "odds on") } else { lang.tr("šance vyp.", "odds off") };
    let sound = if app.sound { lang.tr("zvuk zap.", "sound on") } else { lang.tr("zvuk vyp.", "sound off") };
    for (k, what) in [
        ("H", lang.tr("nápověda", "help")),
        ("T", tips),
        ("P", lang.tr("rychlost", "speed")),
        ("M", sound),
        ("L", lang.other().name()),
        ("Q", lang.tr("konec", "quit")),
    ] {
        let start = hx;
        hx = c.bold(hx, y + 2, k, MUTED, None);
        hx = c.text(hx + 1, y + 2, what, mix(MUTED, PANEL, 0.35), None);
        c.clickable(start, hx, y + 2, Click::Key(key_code(k)));
        hx += 3;
    }
}

fn draw_slider(c: &mut Canvas, app: &App, y: i32, to: u32) {
    let lang = c.lang;
    let l = app.legal();
    let all_in = to == l.max_to;
    let title = if all_in {
        format!("ALL-IN {}", lang.money(to))
    } else {
        format!("{} {}", lang.tr("Navýšit na", "Raise to"), lang.money(to))
    };
    let col = if all_in { RED } else { GOLD };
    c.bold(2, y, &title, col, None);
    let (x0, width) = (26, 32);
    let minus = c.pill(x0 - 4, y, "−", NIGHT, BLUE);
    c.clickable(x0 - 4, minus, y, Click::Key(KeyCode::Left));
    let plus = c.pill(x0 + width + 1, y, "+", NIGHT, BLUE);
    c.clickable(x0 + width + 1, plus, y, Click::Key(KeyCode::Right));

    let (span, last) = ((l.max_to - l.min_to) as f32, width - 1);
    // Na konec posuvníku patří jen all-in.
    let place = (to - l.min_to) as f32 / span.max(1.0) * last as f32;
    let knob = if all_in { last } else { (place.round() as i32).min(last - 1) };
    let bb = app.game.big_blind;
    for k in 0..width {
        let (ch, fg) = match k {
            _ if k == knob => ('●', TEXT),
            _ if k < knob => ('━', mix(GREEN, col, k as f32 / width as f32)),
            _ => ('─', LINE),
        };
        c.put(x0 + k, y, ch, fg, None);
        // Kliknutí vybírá násobky velkého blindu, na krajích nejmenší sázku a all-in.
        let amount = l.min_to + (span * k as f32 / last as f32) as u32;
        let amount = match k {
            0 => l.min_to,
            _ if k == last => l.max_to,
            _ => ((amount + bb / 2) / bb * bb).clamp(l.min_to, l.max_to),
        };
        c.clickable(x0 + k, x0 + k + 1, y, Click::Raise(amount));
    }
    c.text(plus + 1, y, &format!("max {}", lang.money(l.max_to)), MUTED, None);
}

fn draw_hint(c: &mut Canvas, app: &App, x: i32, y: i32) {
    let lang = c.lang;
    let Some(eq) = app.equity else { return };
    let call = app.legal().to_call as f32;
    let need = call / (app.game.total_pot() as f32 + call).max(1.0);
    let good = eq >= need;
    let percent = lang.tr(" %", "%");
    let col = if call == 0.0 { BLUE } else if good { GREEN } else { RED };
    let mut x = c.text(x, y, lang.tr("šance na výhru ", "chance to win "), MUTED, None);
    for k in 0..12 {
        let on = (k as f32 + 0.5) / 12.0 < eq;
        c.put(x + k, y, if on { '▰' } else { '▱' }, if on { col } else { LINE }, None);
    }
    x = c.bold(x + 13, y, &format!("{:.0}{percent}", eq * 100.0), col, None);
    if call > 0.0 {
        let text = format!("{} {:.0}{percent}", lang.tr("na dorovnání stačí", "to call you need"), need * 100.0);
        c.text(x + 2, y, &text, MUTED, None);
    }
}
