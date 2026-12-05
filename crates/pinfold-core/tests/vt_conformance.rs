//! The VT conformance matrix: escape sequences fed to a fresh 4 × 10 engine, each with the
//! result a reference terminal documents, and what PinFold shows. The matrix in
//! `docs/design/vt-conformance.md` is written from this table, and the test fails when that
//! file is stale, a passing case regresses, or a case fails without a known-gap issue.
//! `PINFOLD_UPDATE_CONFORMANCE=1 cargo test -p pinfold-core --test vt_conformance` rewrites it.

use std::fmt::Write;

use pinfold_core::vt::{AlacrittyEngine, VtEngine};
use pinfold_proto::{
    BLINK, BOLD, CURLY_UNDERLINE, DIM, DOUBLE_UNDERLINE, Frame, ITALIC, SINGLE_UNDERLINE, STRIKE,
    UNDERLINE, link,
};

const MATRIX: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../docs/design/vt-conformance.md"
);

struct Case {
    area: &'static str,
    name: &'static str,
    bytes: &'static [u8],
    observe: fn(&mut AlacrittyEngine) -> String,
    expected: &'static str,
    /// A key of `REFERENCES`, then the page or section it documents the case in.
    reference: &'static str,
    gap: Option<u32>,
}

macro_rules! cases {
    (@gap) => { None };
    (@gap $issue:literal) => { Some($issue) };
    ($($area:literal $name:literal $bytes:expr => $observe:expr, $expected:literal, $reference:literal $(, gap $issue:literal)?;)*) => {
        [$(Case { area: $area, name: $name, bytes: $bytes, observe: $observe, expected: $expected,
            reference: $reference, gap: cases!(@gap $($issue)?) },)*]
    };
}

const REFERENCES: &[(&str, &str)] = &[
    ("pinfold", "../adr/"),
    ("threat", "threat-model.md"),
    ("uax11", "https://www.unicode.org/reports/tr11/"),
    ("uts51", "https://www.unicode.org/reports/tr51/"),
    ("unicode", "https://www.unicode.org/versions/latest/"),
    ("vt100", "https://vt100.net/emu/dec_ansi_parser"),
    ("vt510", "https://vt100.net/docs/vt510-rm/"),
    ("ghostty", "https://ghostty.org/docs/vt/"),
    (
        "xterm",
        "https://invisible-island.net/xterm/ctlseqs/ctlseqs.html",
    ),
    ("vttest", "https://invisible-island.net/vttest/"),
    (
        "ecma48",
        "https://ecma-international.org/publications-and-standards/standards/ecma-48/",
    ),
    ("underlines", "https://sw.kovidgoyal.net/kitty/underlines/"),
    (
        "kitty",
        "https://sw.kovidgoyal.net/kitty/keyboard-protocol/",
    ),
    (
        "osc8",
        "https://gist.github.com/egmontkob/eb114294efbcd5adb1944c9f3cb5feda",
    ),
    (
        "osc133",
        "https://gitlab.freedesktop.org/Per_Bothner/specifications/blob/master/proposals/semantic-prompts.md",
    ),
    (
        "sync",
        "https://contour-terminal.org/vt-extensions/synchronized-output/",
    ),
];

fn frame(engine: &AlacrittyEngine) -> Frame {
    let mut frame = Frame::default();
    engine.frame(&mut frame);
    frame
}

/// Each row of the view as the window draws it, without trailing spaces, between bars.
fn screen(engine: &mut AlacrittyEngine) -> String {
    let frame = frame(engine);
    let rows = frame.cells.chunks(usize::from(frame.columns));
    let text = rows.map(|row| row.iter().map(|cell| cell.character).collect::<String>());
    text.map(|row| row.trim_end().to_string())
        .collect::<Vec<_>>()
        .join("|")
}

/// The cursor as `row,column`, counted from 0.
fn cursor(engine: &mut AlacrittyEngine) -> String {
    frame(engine)
        .cursor
        .map_or("hidden".into(), |(row, column)| format!("{row},{column}"))
}

/// The cursor's shape, and whether it blinks.
fn shape(engine: &mut AlacrittyEngine) -> String {
    let frame = frame(engine);
    let blink = if frame.cursor_blinking {
        "blinking"
    } else {
        "steady"
    };
    format!("{:?} {blink}", frame.cursor_shape).to_lowercase()
}

fn screen_cursor(engine: &mut AlacrittyEngine) -> String {
    format!("{} @{}", screen(engine), cursor(engine))
}

/// The first cell's colours and style, with a fresh engine's colours named.
fn cell(engine: &mut AlacrittyEngine) -> String {
    let blank = frame(&AlacrittyEngine::new(4, 10)).cells[0];
    let cell = frame(engine).cells[0];
    let name = |colour: u32| match colour & 0x00ff_ffff {
        c if c == blank.foreground & 0x00ff_ffff => "default-fg".into(),
        c if c == blank.background & 0x00ff_ffff => "default-bg".into(),
        c => format!("{c:06x}"),
    };
    let mut shown = format!("{} on {}", name(cell.foreground), name(cell.background));
    for (bit, word) in [(BOLD, " bold"), (ITALIC, " italic")] {
        if cell.style() & bit != 0 {
            shown += word;
        }
    }
    shown += match cell.foreground & UNDERLINE {
        SINGLE_UNDERLINE => " underline",
        DOUBLE_UNDERLINE => " double-underline",
        CURLY_UNDERLINE => " curly-underline",
        _ => "",
    };
    for (bit, word) in [(STRIKE, " strike"), (DIM, " dim"), (BLINK, " blink")] {
        if cell.foreground & bit != 0 {
            shown += word;
        }
    }
    shown
}

fn modes(engine: &mut AlacrittyEngine) -> String {
    let frame = frame(engine);
    format!(
        "mouse {:?} {:?}, paste {}, app-cursor {}, alt-scroll {}",
        frame.mouse,
        frame.mouse_encoding,
        engine.bracketed_paste(),
        frame.app_cursor,
        frame.alternate_scroll
    )
}

thread_local! {
    /// What the case's bytes asked the terminal to answer, for `replies` to show.
    static REPLIES: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The terminal's answers to the case's bytes, or `none`.
fn replies(_: &mut AlacrittyEngine) -> String {
    REPLIES.with_borrow(|replies| {
        if replies.is_empty() {
            "none".into()
        } else {
            bytes_shown(replies)
        }
    })
}

fn link(engine: &mut AlacrittyEngine) -> String {
    let at = |column| engine.hyperlink(engine.position(0, column));
    format!("{:?} {:?}", at(0), at(1))
}

fn cwd(engine: &mut AlacrittyEngine) -> String {
    engine
        .cwd()
        .map_or("none".into(), |cwd| format!("{}:{}", cwd.host, cwd.path))
}

fn marks(engine: &mut AlacrittyEngine) -> String {
    let marks = engine.shell_marks();
    format!(
        "{:?} exit {:?}, {} finished, {} prompts",
        marks.phase, marks.exit, marks.finished, marks.prompts
    )
}

fn osc_colours(engine: &mut AlacrittyEngine) -> String {
    let (cursor, background) = engine.colours();
    let hex = |colour: Option<u32>| colour.map_or("none".into(), |c| format!("{c:06x}"));
    format!("cursor {}, background {}", hex(cursor), hex(background))
}

fn clipboard(engine: &mut AlacrittyEngine) -> String {
    format!("{} writes", frame(engine).clipboard_writes)
}

/// The latest agent signal, and the notification's text; the matrix turns toasts on.
fn notice(engine: &mut AlacrittyEngine) -> String {
    let latest = engine.agent_marks().latest;
    let toast = engine
        .take_toast()
        .map_or("none".into(), |toast| toast.text);
    format!("{latest:?}, toast {toast}")
}

/// The progress state and percent, then what `notice` shows.
fn progress(engine: &mut AlacrittyEngine) -> String {
    let (state, percent) = link::progress_parts(engine.progress());
    format!("state {state}, {percent}%, {}", notice(engine))
}

fn widen(engine: &mut AlacrittyEngine) -> String {
    engine.resize(4, 20);
    screen(engine)
}

/// The cursor's row stays put, so the line's start moves into history; this looks one row up.
fn narrow(engine: &mut AlacrittyEngine) -> String {
    engine.resize(4, 5);
    engine.scroll(1);
    screen(engine)
}

/// The alternate screen holds one cell until it is entered (#547), so it must come at the size
/// the pane has then.
fn alt_after_widen(engine: &mut AlacrittyEngine) -> String {
    engine.resize(4, 20);
    engine.feed(b"\x1b[?1049h\r01234567890123456789", &mut Vec::new());
    screen(engine)
}

/// Leaving the alternate screen keeps nothing of it, and the main screen takes a resize there.
fn alt_resized_then_left(engine: &mut AlacrittyEngine) -> String {
    engine.resize(4, 20);
    engine.feed(b"\x1b[?1049l", &mut Vec::new());
    screen(engine)
}

fn shrink_to_nothing(engine: &mut AlacrittyEngine) -> String {
    engine.resize(0, 0);
    format!("{:?} {}", engine.size(), screen(engine))
}

fn ended_sync(engine: &mut AlacrittyEngine) -> String {
    let held = screen(engine);
    engine.end_sync(&mut Vec::new());
    format!("held {held:?}, then {:?}", screen(engine))
}

fn screen_cwd(engine: &mut AlacrittyEngine) -> String {
    format!("{} cwd {}", screen(engine), cwd(engine))
}

fn grow_huge(engine: &mut AlacrittyEngine) -> String {
    engine.resize(u16::MAX, u16::MAX);
    format!("{:?} {}", engine.size(), engine.line_text(0))
}

fn grow_huge_and_back(engine: &mut AlacrittyEngine) -> String {
    engine.resize(u16::MAX, u16::MAX);
    engine.resize(4, 10);
    screen(engine)
}

/// `N` bytes of `fill`, starting with `head` and ending with `tail`.
const fn filled<const N: usize>(head: &[u8], fill: u8, tail: &[u8]) -> [u8; N] {
    let mut bytes = [fill; N];
    let mut index = 0;
    while index < head.len() {
        bytes[index] = head[index];
        index += 1;
    }
    let mut index = 0;
    while index < tail.len() {
        bytes[N - tail.len() + index] = tail[index];
        index += 1;
    }
    bytes
}

/// An OSC 7 path past `MAX_SEQUENCE`, then text.
static LONG_OSC: [u8; pinfold_core::vt::MAX_SEQUENCE + 20] =
    filled(b"\x1b]7;file://h/", b'a', b"\x07ok");
/// A synchronized update holding more than `MAX_HELD`, never ended.
static LONG_SYNC: [u8; pinfold_core::vt::MAX_HELD + 20] = filled(b"\x1b[?2026h", b'x', b"");

#[rustfmt::skip]
const CASES: &[Case] = &cases! {
    "Cursor" "CUP moves to row;column" b"\x1b[2;3H" => cursor, "1,2", "ghostty csi/cup";
    "Cursor" "CUP with no parameters goes home" b"ab\x1b[H" => cursor, "0,0", "ghostty csi/cup";
    "Cursor" "CUP clamps to the screen" b"\x1b[99;99H" => cursor, "3,9", "ghostty csi/cup";
    "Cursor" "CUU stops at the top" b"\x1b[3;3H\x1b[5A" => cursor, "0,2", "ghostty csi/cuu";
    "Cursor" "CUU 0 moves one" b"\x1b[3;1H\x1b[0A" => cursor, "1,0", "ghostty csi/cuu";
    "Cursor" "CUD moves down" b"\x1b[2B" => cursor, "2,0", "ghostty csi/cud";
    "Cursor" "CUF stops at the right margin" b"\x1b[20C" => cursor, "0,9", "ghostty csi/cuf";
    "Cursor" "CUB moves left" b"\x1b[1;5H\x1b[2D" => cursor, "0,2", "ghostty csi/cub";
    "Cursor" "CHA sets the column" b"\x1b[5G" => cursor, "0,4", "xterm CHA";
    "Cursor" "HPA sets the column" b"\x1b[7`" => cursor, "0,6", "ghostty csi/hpa";
    "Cursor" "VPA sets the row" b"\x1b[3d" => cursor, "2,0", "ghostty csi/vpa";
    "Cursor" "CNL goes to the start of a later row" b"ab\x1b[2E" => cursor, "2,0", "ghostty csi/cnl";
    "Cursor" "CPL goes to the start of an earlier row" b"\x1b[3;5H\x1b[2F" => cursor, "0,0", "ghostty csi/cpl";
    "Cursor" "BS stops at the left margin" b"\x08\x08" => cursor, "0,0", "ghostty control/bs";
    "Cursor" "CR and LF" b"ab\r\ncd" => screen_cursor, "ab|cd|| @1,2", "ghostty control/lf";
    "Cursor" "DECSC and DECRC" b"\x1b[2;3H\x1b7\x1b[H\x1b8" => cursor, "1,2", "ghostty esc/decrc";
    "Cursor" "the last column leaves a wrap pending" b"0123456789" => cursor, "0,9", "vttest 1";
    "Cursor" "CR clears a pending wrap" b"0123456789\rX" => screen_cursor, "X123456789||| @0,1", "vttest 1";
    "Cursor" "a fresh cursor is the default, a steady block" b"" => shape, "block steady", "ghostty csi/decscusr";
    "Cursor" "DECSCUSR 1 is a blinking block" b"\x1b[1 q" => shape, "block blinking", "vt510 DECSCUSR";
    "Cursor" "DECSCUSR 2 is a steady block" b"\x1b[5 q\x1b[2 q" => shape, "block steady", "vt510 DECSCUSR";
    "Cursor" "DECSCUSR 3 is a blinking underline" b"\x1b[3 q" => shape, "underline blinking", "vt510 DECSCUSR";
    "Cursor" "DECSCUSR 4 is a steady underline" b"\x1b[4 q" => shape, "underline steady", "vt510 DECSCUSR";
    "Cursor" "DECSCUSR 5 is a blinking bar" b"\x1b[5 q" => shape, "bar blinking", "xterm DECSCUSR";
    "Cursor" "DECSCUSR 6 is a steady bar" b"\x1b[6 q" => shape, "bar steady", "xterm DECSCUSR";
    "Cursor" "DECSCUSR 0 restores the default" b"\x1b[5 q\x1b[0 q" => shape, "block steady", "ghostty csi/decscusr";
    "Cursor" "DECSCUSR with no Ps is 0" b"\x1b[3 q\x1b[ q" => shape, "block steady", "ghostty csi/decscusr";
    "Cursor" "DECSCUSR 7 is ignored" b"\x1b[3 q\x1b[7 q" => shape, "underline blinking", "ghostty csi/decscusr";
    "Erase" "ED 0 erases to the end of the screen" b"abc\r\ndef\x1b[1;2H\x1b[J" => screen, "a|||", "ghostty csi/ed";
    "Erase" "ED 1 erases to the cursor" b"abc\r\ndef\x1b[2;2H\x1b[1J" => screen, "|  f||", "ghostty csi/ed";
    "Erase" "ED 2 erases the screen, not moving the cursor" b"abc\x1b[2J" => screen_cursor, "||| @0,3", "ghostty csi/ed";
    "Erase" "EL 0 erases to the end of the line" b"abcdef\x1b[1;3H\x1b[K" => screen, "ab|||", "ghostty csi/el";
    "Erase" "EL 1 erases to the cursor" b"abcdef\x1b[1;3H\x1b[1K" => screen, "   def|||", "ghostty csi/el";
    "Erase" "EL 2 erases the line" b"abcdef\x1b[2K" => screen, "|||", "ghostty csi/el";
    "Erase" "ECH erases characters in place" b"abcdef\x1b[1;2H\x1b[2X" => screen_cursor, "a  def||| @0,1", "ghostty csi/ech";
    "Erase" "DECALN fills the screen with E" b"ab\x1b#8" => screen_cursor, "EEEEEEEEEE|EEEEEEEEEE|EEEEEEEEEE|EEEEEEEEEE @0,0", "ghostty esc/decaln";
    "Erase" "DECALN resets the scroll region" b"\x1b[1;2r\x1b#8\x1b[2;1H\nX" => screen, "EEEEEEEEEE|EEEEEEEEEE|XEEEEEEEEE|EEEEEEEEEE", "xterm DECALN";
    "Scroll" "LF at the foot scrolls the screen" b"1\r\n2\r\n3\r\n4\r\n5" => screen, "2|3|4|5", "ghostty control/lf";
    "Scroll" "DECSTBM homes the cursor" b"ab\x1b[2;3r" => cursor, "0,0", "ghostty csi/decstbm";
    "Scroll" "LF at a region's foot scrolls only the region" b"top\r\na\r\nb\r\nfoot\x1b[2;3r\x1b[3;1Hc\r\nd" => screen, "top|c|d|foot", "vttest 2";
    "Scroll" "SU scrolls up" b"a\r\nb\r\nc\r\nd\x1b[S" => screen, "b|c|d|", "ghostty csi/su";
    "Scroll" "SD scrolls down" b"a\r\nb\r\nc\r\nd\x1b[T" => screen, "|a|b|c", "ghostty csi/sd";
    "Scroll" "RI at the top scrolls down" b"a\r\nb\x1b[H\x1bM" => screen, "|a|b|", "ghostty esc/ri";
    "Scroll" "IND at the foot scrolls up" b"a\r\nb\r\nc\r\nd\x1bD" => screen, "b|c|d|", "ghostty esc/ind";
    "Scroll" "NEL is CR and LF" b"ab\x1bEc" => screen_cursor, "ab|c|| @1,1", "xterm NEL";
    "Margins" "SU scrolls only the region" b"a\r\nb\r\nc\r\nd\x1b[2;3r\x1b[S" => screen, "a|c||d", "ghostty csi/su";
    "Margins" "SD scrolls only the region" b"a\r\nb\r\nc\r\nd\x1b[2;3r\x1b[T" => screen, "a||b|d", "ghostty csi/sd";
    "Margins" "DECOM clamps CUP to the region" b"\x1b[2;3r\x1b[?6h\x1b[9;1H" => cursor, "2,0", "xterm DECOM";
    "Margins" "DECSTBM with DECOM homes to the region" b"\x1b[?6h\x1b[2;3r" => cursor, "1,0", "ghostty csi/decstbm";
    "Margins" "CSI s without mode 69 saves the cursor" b"\x1b[2;3H\x1b[s\x1b[H\x1b[u" => cursor, "1,2", "ghostty csi/decslrm";
    "Margins" "DECRQM says mode 69 is not recognised" b"\x1b[?69$p" => replies, "ESC[?69;0$y", "xterm DECRQM";
    "Margins" "DECSLRM keeps text inside the margins" b"\x1b[?69h\x1b[2;5s\x1b[1;2Habcdef" => screen, " abcd| ef||", "ghostty csi/decslrm", gap 535;
    "Margins" "DECSLRM moves the cursor home" b"\x1b[3;3H\x1b[?69h\x1b[2;5s" => cursor, "0,0", "ghostty csi/decslrm", gap 535;
    "Resets" "RIS restores the default cursor shape" b"\x1b[6 q\x1bc" => shape, "block steady", "ghostty esc/ris";
    "Resets" "RIS clears the screen and shows the cursor home" b"abc\x1b[?25l\x1bc" => screen_cursor, "||| @0,0", "ghostty esc/ris";
    "Resets" "RIS resets SGR" b"\x1b[1;31m\x1bcX" => cell, "default-fg on default-bg", "ghostty esc/ris";
    "Resets" "RIS resets the scroll region" b"\x1b[1;2r\x1bc\x1b[2;1H\nX" => screen, "||X|", "ghostty esc/ris";
    "Resets" "DECSTR keeps the screen and shows the cursor" b"abc\x1b[?25l\x1b[!p" => screen_cursor, "abc||| @0,3", "vt510 DECSTR";
    "Resets" "DECSTR resets SGR" b"\x1b[1;31m\x1b[!pX" => cell, "default-fg on default-bg", "vt510 DECSTR";
    "Resets" "DECSTR turns origin mode off" b"\x1b[2;3r\x1b[?6h\x1b[!p\x1b[1;1H" => cursor, "0,0", "vt510 DECSTR";
    "Resets" "DECSTR turns insert mode off" b"abc\x1b[4h\x1b[!p\x1b[HX" => screen, "Xbc|||", "vt510 DECSTR";
    "Resets" "DECSTR resets the scroll region" b"\x1b[1;2r\x1b[!p\x1b[2;1H\nX" => screen, "||X|", "vt510 DECSTR";
    "Resets" "DECSTR homes the saved cursor" b"\x1b[2;3H\x1b7\x1b[!p\x1b[4;4H\x1b8" => cursor, "0,0", "vt510 DECSTR";
    "Insert/delete" "ICH inserts blanks" b"abcd\x1b[1;2H\x1b[2@" => screen, "a  bcd|||", "ghostty csi/ich";
    "Insert/delete" "DCH deletes characters" b"abcdef\x1b[1;2H\x1b[2P" => screen, "adef|||", "ghostty csi/dch";
    "Insert/delete" "IL inserts lines" b"a\r\nb\r\nc\x1b[2;1H\x1b[L" => screen, "a||b|c", "ghostty csi/il";
    "Insert/delete" "DL deletes lines" b"a\r\nb\r\nc\x1b[1;1H\x1b[M" => screen, "b|c||", "ghostty csi/dl";
    "Insert/delete" "IL outside the scroll region does nothing" b"a\r\nb\x1b[2;3r\x1b[4;1H\x1b[L" => screen, "a|b||", "ghostty csi/il";
    "Insert/delete" "IRM inserts text" b"abc\x1b[1;1H\x1b[4hX" => screen, "Xabc|||", "xterm IRM";
    "Insert/delete" "REP repeats the last character" b"a\x1b[3b" => screen, "aaaa|||", "ghostty csi/rep";
    "Tabs" "HT goes to the next stop of eight" b"\tx" => screen_cursor, "        x||| @0,9", "ecma48 HT";
    "Tabs" "HT stops at the right margin" b"\t\t\t" => cursor, "0,9", "ecma48 HT";
    "Tabs" "HTS sets a stop" b"\x1b[1;4H\x1bH\x1b[H\tx" => screen, "   x|||", "xterm HTS";
    "Tabs" "TBC 3 clears every stop" b"\x1b[3g\tx" => screen, "         x|||", "ghostty csi/tbc";
    "Tabs" "CBT goes back a stop" b"\x1b[1;10H\x1b[Z" => cursor, "0,8", "ghostty csi/cbt";
    "Tabs" "CHT goes forward stops" b"\x1b[2I" => cursor, "0,9", "ghostty csi/cht";
    "Charsets" "ESC ( 0 draws DEC line drawing in G0" b"\x1b(0lqkx\x1b(Bq" => screen, "┌─┐│q|||", "vttest 3";
    "Charsets" "SO shifts to G1 and SI back to G0" b"\x1b)0\x0eq\x0fq" => screen, "─q|||", "vttest 3";
    "Charsets" "DECRC restores the saved set" b"\x1b(0\x1b7\x1b(B\x1b8q" => screen, "─|||", "xterm DECSC";
    "Charsets" "RIS resets to ASCII" b"\x1b(0\x1bcq" => screen, "q|||", "ghostty esc/ris";
    "Charsets" "LS2 invokes G2" b"\x1b*0\x1bnq" => screen, "─|||", "xterm LS2", gap 533;
    "Charsets" "LS3 invokes G3" b"\x1b+0\x1boq" => screen, "─|||", "xterm LS3", gap 533;
    "Charsets" "SS2 shifts one character to G2" b"\x1b*0\x1bNqq" => screen, "─q|||", "xterm SS2", gap 533;
    "Charsets" "SS3 shifts one character to G3" b"\x1b+0\x1bOqq" => screen, "─q|||", "xterm SS3", gap 533;
    "Charsets" "ESC ( A draws # as a pound sign" b"\x1b(A#" => screen, "£|||", "vttest 3", gap 534;
    "SGR" "38;2 sets a truecolor foreground" b"\x1b[38;2;1;2;3mX" => cell, "010203 on default-bg", "xterm SGR";
    "SGR" "38:2 with colons sets a truecolor foreground" b"\x1b[38:2::1:2:3mX" => cell, "010203 on default-bg", "xterm SGR";
    "SGR" "48;2 sets a truecolor background" b"\x1b[48;2;250;0;9mX" => cell, "default-fg on fa0009", "xterm SGR";
    "SGR" "38;5 picks from the 6x6x6 cube" b"\x1b[38;5;196mX" => cell, "ff0000 on default-bg", "xterm SGR";
    "SGR" "48;5 picks from the grey ramp" b"\x1b[48;5;232mX" => cell, "default-fg on 080808", "xterm SGR";
    "SGR" "1 is bold" b"\x1b[1mX" => cell, "default-fg on default-bg bold", "xterm SGR";
    "SGR" "3 is italic" b"\x1b[3mX" => cell, "default-fg on default-bg italic", "xterm SGR";
    "SGR" "2 is faint" b"\x1b[2mX" => cell, "default-fg on default-bg dim", "ecma48 8.3.117 SGR";
    "SGR" "22 ends faint and nothing else" b"\x1b[2;3m\x1b[22mX" => cell, "default-fg on default-bg italic", "ecma48 8.3.117 SGR";
    "SGR" "22 ends bold as well" b"\x1b[1;2m\x1b[22mX" => cell, "default-fg on default-bg", "xterm SGR";
    "SGR" "4 is underlined" b"\x1b[4mX" => cell, "default-fg on default-bg underline", "ecma48 8.3.117 SGR";
    "SGR" "4:2 is doubly underlined" b"\x1b[4:2mX" => cell, "default-fg on default-bg double-underline", "underlines";
    "SGR" "21 is doubly underlined" b"\x1b[21mX" => cell, "default-fg on default-bg double-underline", "ecma48 8.3.117 SGR", gap 583;
    "SGR" "4:3 is a curly underline" b"\x1b[4:3mX" => cell, "default-fg on default-bg curly-underline", "underlines";
    "SGR" "4:4 dotted draws as one underline" b"\x1b[4:4mX" => cell, "default-fg on default-bg underline", "underlines";
    "SGR" "24 ends underline and nothing else" b"\x1b[1;4m\x1b[24mX" => cell, "default-fg on default-bg bold", "ecma48 8.3.117 SGR";
    "SGR" "24 ends a curly underline" b"\x1b[4:3m\x1b[24mX" => cell, "default-fg on default-bg", "underlines";
    "SGR" "5 is slowly blinking" b"\x1b[5mX" => cell, "default-fg on default-bg blink", "ecma48 8.3.117 SGR";
    "SGR" "6 is rapidly blinking" b"\x1b[6mX" => cell, "default-fg on default-bg blink", "ecma48 8.3.117 SGR";
    "SGR" "25 ends blinking and nothing else" b"\x1b[5;9m\x1b[25mX" => cell, "default-fg on default-bg strike", "ecma48 8.3.117 SGR";
    "SGR" "9 is crossed out" b"\x1b[9mX" => cell, "default-fg on default-bg strike", "ecma48 8.3.117 SGR";
    "SGR" "29 ends crossed out and nothing else" b"\x1b[9;3m\x1b[29mX" => cell, "default-fg on default-bg italic", "ecma48 8.3.117 SGR";
    "SGR" "0 ends every line and style" b"\x1b[1;2;3;4;5;9m\x1b[0mX" => cell, "default-fg on default-bg", "ecma48 8.3.117 SGR";
    "SGR" "7 swaps the colours" b"\x1b[7mX" => cell, "default-bg on default-fg", "xterm SGR";
    "SGR" "0 resets everything" b"\x1b[1;3;38;5;196m\x1b[0mX" => cell, "default-fg on default-bg", "xterm SGR";
    "SGR" "39 resets the foreground" b"\x1b[38;5;196;39mX" => cell, "default-fg on default-bg", "xterm SGR";
    "SGR" "OSC 4 changes a palette slot" b"\x1b]4;1;rgb:01/02/03\x07\x1b[31mX" => cell, "010203 on default-bg", "ghostty osc/4";
    "Unicode" "a wide character takes two columns" "中a".as_bytes() => screen_cursor, "中 a||| @0,3", "uax11";
    "Unicode" "a wide character at the last column wraps" "\x1b[1;10H中".as_bytes() => screen_cursor, "|中|| @1,2", "uax11";
    "Unicode" "a combining mark joins the cell before it" "e\u{301}x".as_bytes() => screen_cursor, "e\u{301}x||| @0,2", "unicode 2.11 Combining Characters", gap 446;
    "Unicode" "an emoji takes two columns" "😀a".as_bytes() => cursor, "0,3", "uax11";
    "Unicode" "VS15 keeps a text-default emoji narrow" "❤\u{fe0e}a".as_bytes() => cursor, "0,2", "uts51 Emoji and Text Presentation Sequences";
    "Unicode" "VS16 makes a text-default emoji wide" "❤\u{fe0f}a".as_bytes() => cursor, "0,3", "uts51 Emoji and Text Presentation Sequences", gap 537;
    "Unicode" "a regional indicator pair at the last column wraps as one wide flag" "\x1b[1;10H🇺🇸".as_bytes() => cursor, "1,2", "uts51 Emoji Sequences", gap 538;
    "Unicode" "a ZWJ sequence is one wide emoji" "👨\u{200d}👩\u{200d}👧a".as_bytes() => cursor, "0,3", "uts51 Emoji ZWJ Sequences", gap 538;
    "Unicode" "a skin-tone modifier joins its base" "👍🏽a".as_bytes() => cursor, "0,3", "uts51 Emoji Modifiers", gap 538;
    "Wrap" "autowrap continues on the next row" b"0123456789ab" => screen_cursor, "0123456789|ab|| @1,2", "vttest 1";
    "Wrap" "DECAWM off overwrites the last column" b"\x1b[?7l0123456789ab" => screen, "012345678b|||", "xterm DECAWM";
    "Wrap" "a wrapped line reflows when widened" b"0123456789ab" => widen, "0123456789ab|||", "pinfold 0029-history-reflows-at-read-time.md";
    "Wrap" "a line reflows when narrowed, keeping its text" b"abcdefgh" => narrow, "abcde|fgh||", "pinfold 0029-history-reflows-at-read-time.md";
    "Alternate screen" "1049 shows a clear alternate screen, keeping the cursor" b"main\x1b[?1049halt" => screen, "    alt|||", "xterm Alternate Screen Buffer";
    "Alternate screen" "1049 reset restores the screen and cursor" b"main\x1b[?1049halt\x1b[?1049l" => screen_cursor, "main||| @0,4", "xterm Alternate Screen Buffer";
    "Alternate screen" "1049 again shows a clear alternate screen" b"main\x1b[?1049halt\x1b[?1049l\x1b[?1049h" => screen, "|||", "xterm Alternate Screen Buffer";
    "Alternate screen" "1049 after a resize shows a screen of the new size" b"main" => alt_after_widen, "01234567890123456789|||", "xterm Alternate Screen Buffer";
    "Alternate screen" "a resize on the alternate screen reaches the main one" b"0123456789ab\x1b[?1049halt" => alt_resized_then_left, "0123456789ab|||", "pinfold 0029-history-reflows-at-read-time.md";
    "OSC" "OSC 7 reports the working directory" b"\x1b]7;file://host/tmp/a%20b\x07" => cwd, "host:/tmp/a b", "ghostty osc/7";
    "OSC" "OSC 7 refuses a URL that is not file:" b"\x1b]7;http://host/tmp\x07" => cwd, "none", "ghostty osc/7";
    "OSC" "OSC 8 links the text between its marks" b"\x1b]8;;https://e.x\x1b\\L\x1b]8;;\x1b\\M" => link, "Some(\"https://e.x\") None", "osc8";
    "OSC" "OSC 133 A B C D;2 marks a finished command" b"\x1b]133;A\x07\x1b]133;B\x07\x1b]133;C\x07\x1b]133;D;2\x07" => marks, "Finished exit Some(2), 1 finished, 1 prompts", "osc133";
    "OSC" "OSC 0 sets the title, not the screen" b"\x1b]0;title\x07x" => screen, "x|||", "ghostty osc/0";
    "OSC" "OSC 11 and 12 set the background and cursor colours" b"\x1b]11;rgb:12/34/56\x07\x1b]12;#abcdef\x07" => osc_colours, "cursor abcdef, background 123456", "xterm OSC";
    "OSC" "OSC 10 sets the foreground" b"\x1b]10;rgb:01/02/03\x07X" => cell, "010203 on default-bg", "ghostty osc/1x";
    "OSC" "OSC 110 resets the foreground" b"\x1b]10;rgb:01/02/03\x07\x1b]110\x07X" => cell, "default-fg on default-bg", "ghostty osc/11x";
    "OSC" "OSC 111 and 112 reset the background and cursor" b"\x1b]11;rgb:12/34/56\x07\x1b]12;#abcdef\x07\x1b]111\x07\x1b]112\x07" => osc_colours, "cursor none, background none", "ghostty osc/11x";
    "OSC" "OSC 104 resets a palette slot" b"\x1b]4;1;rgb:01/02/03\x07\x1b]104;1\x07\x1b[31mX" => cell, "ff8a8a on default-bg", "ghostty osc/104";
    "OSC" "OSC 104 with no slot resets every slot" b"\x1b]4;1;rgb:01/02/03\x07\x1b]104\x07\x1b[31mX" => cell, "ff8a8a on default-bg", "ghostty osc/104";
    "OSC" "an OSC 10 query is not answered" b"\x1b]10;?\x07" => replies, "none", "threat T3";
    "OSC" "OSC 52 writes are counted" b"\x1b]52;c;aGk=\x07" => clipboard, "1 writes", "ghostty osc/52";
    "OSC" "an OSC 52 read is not answered" b"\x1b]52;c;?\x07" => replies, "none", "threat T3";
    "OSC" "OSC 9 is a notification" b"\x1b]9;done\x07" => notice, "Some(Notified), toast done", "ghostty osc/9";
    "OSC" "OSC 9;4 is progress, not a notification" b"\x1b]9;4;1;100\x07" => progress, "state 1, 100%, None, toast none", "ghostty osc/conemu";
    "OSC" "OSC 777 notify is a toast, not an agent signal" b"\x1b]777;notify;Build;done\x07" => notice, "None, toast Build: done", "pinfold 0051-needs-you-inbox-and-alerts.md";
    "OSC" "OSC 7501 blocked is an agent waiting" b"\x1b]7501;state=blocked:app=codex\x07" => notice, "Some(Blocked), toast none", "pinfold 0046-agent-panes-read-needs-you-from-output.md";
    "OSC" "OSC 7501 working is an agent running" b"\x1b]7501;state=working\x07" => notice, "Some(Working), toast none", "pinfold 0046-agent-panes-read-needs-you-from-output.md";
    "Modes" "DECTCEM hides the cursor" b"\x1b[?25l" => cursor, "hidden", "xterm DECTCEM";
    "Modes" "DECOM counts rows from the region" b"\x1b[2;3r\x1b[?6h\x1b[1;1H" => cursor, "1,0", "vttest 1";
    "Modes" "DECCKM and 2004" b"\x1b[?1h\x1b[?2004h" => modes, "mouse Off Legacy, paste true, app-cursor true, alt-scroll false", "xterm DECSET";
    "Modes" "1000 reports clicks" b"\x1b[?1000h" => modes, "mouse Click Legacy, paste false, app-cursor false, alt-scroll false", "xterm Mouse Tracking";
    "Modes" "1002 with 1006 reports drags as SGR" b"\x1b[?1002h\x1b[?1006h" => modes, "mouse Drag Sgr, paste false, app-cursor false, alt-scroll false", "xterm Mouse Tracking";
    "Modes" "1003 with 1005 reports motion as UTF-8" b"\x1b[?1003h\x1b[?1005h" => modes, "mouse Motion Utf8, paste false, app-cursor false, alt-scroll false", "xterm Mouse Tracking";
    "Modes" "1007 reset stops the wheel sending arrows" b"\x1b[?1049h\x1b[?1007l" => modes, "mouse Off Legacy, paste false, app-cursor false, alt-scroll false", "xterm Alt and Meta Keys";
    "Modes" "2026 holds output until the update ends" b"\x1b[?2026hX" => ended_sync, "held \"|||\", then \"X|||\"", "sync";
    "Modes" "DECRQM says focus mode 1004 is set" b"\x1b[?1004h\x1b[?1004$p" => replies, "ESC[?1004;1$y", "xterm DECRQM";
    "Modes" "the kitty keyboard query gets its flags" b"\x1b[?u" => replies, "ESC[?0u", "kitty Detection of support for this protocol", gap 539;
    "Modes" "a kitty keyboard push sets its flags" b"\x1b[>1u\x1b[?u" => replies, "ESC[?1u", "kitty Progressive enhancement", gap 539;
    "Hostile" "a parameter past u16 clamps" b"\x1b[3;3H\x1b[99999999999999999999A" => cursor, "0,2", "vt100";
    "Hostile" "REP of 65535 writes 65535 more" b"a\x1b[65535b" => screen, "aaaaaaaaaa|aaaaaaaaaa|aaaaaaaaaa|aaaaaa", "ghostty csi/rep";
    "Hostile" "invalid UTF-8 shows U+FFFD" b"\xffa" => screen, "\u{fffd}a|||", "unicode 3.9 U+FFFD Substitution";
    "Hostile" "CAN aborts a sequence" b"\x1b[2\x18J" => screen, "J|||", "vt100";
    "Hostile" "an inverted scroll region is ignored" b"a\r\nb\r\nc\r\nd\x1b[3;2r\r\ne" => screen, "b|c|d|e", "ghostty csi/decstbm";
    "Hostile" "a DCS string shows nothing" b"\x1bPq#0;2;0;0;0~-\x1b\\ok" => screen, "ok|||", "vt100";
    "Hostile" "a resize to 0 x 0 clamps to 1 x 2" b"abc" => shrink_to_nothing, "(1, 2) c", "pinfold 0006-vt-engine.md";
    "Hostile" "an OSC string past MAX_SEQUENCE is dropped, not the text after" &LONG_OSC => screen_cwd, "ok||| cwd none", "threat T3";
    "Hostile" "an update past MAX_HELD shows without its end" &LONG_SYNC => screen, "xxxxxxxxxx|xxxxxxxxxx|xxxxxxxxxx|xxxxxx", "sync";
    "Hostile" "a resize past the maximum clamps to 1024 x 1024" b"abc" => grow_huge, "(1024, 1024) abc", "pinfold 0006-vt-engine.md";
    "Hostile" "a huge resize and back keeps the text" b"abc" => grow_huge_and_back, "abc|||", "pinfold 0006-vt-engine.md";
};

/// Text as itself, ESC by name, and other controls, ZWJ, variation selectors and invalid
/// UTF-8 as escapes.
fn bytes_shown(bytes: &[u8]) -> String {
    let mut shown = String::new();
    for chunk in bytes.utf8_chunks() {
        for character in chunk.valid().chars() {
            match character {
                '\x1b' => shown += "ESC",
                c if c.is_control() => shown.extend(c.escape_default()),
                // Invisible, so a reader could not tell the cases apart.
                c @ ('\u{200d}' | '\u{fe00}'..='\u{fe0f}') => shown.extend(c.escape_unicode()),
                c => shown.push(c),
            }
        }
        for byte in chunk.invalid() {
            let _ = write!(shown, "\\x{byte:02x}");
        }
    }
    counted(&shown)
}

/// Runs of more than 16 of a character as the character and its count, so filler stays short.
fn counted(text: &str) -> String {
    let mut shown = String::new();
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        let mut run = 1;
        while characters.next_if_eq(&character).is_some() {
            run += 1;
        }
        if run > 16 {
            let _ = write!(shown, "{character}×{run}");
        } else {
            shown.extend(std::iter::repeat_n(character, run));
        }
    }
    shown
}

fn reference(key: &str) -> Option<String> {
    let (source, page) = key.split_once(' ').unwrap_or((key, ""));
    let (_, base) = REFERENCES.iter().find(|(name, _)| *name == source)?;
    Some(match source {
        "ghostty" => format!("[Ghostty {page}]({base}{page})"),
        "vt510" => format!("[VT510 {page}]({base}{page}.html)"),
        "pinfold" => format!("[{}]({base}{page})", &page[..8]),
        _ if page.is_empty() => format!("[{source}]({base})"),
        _ => format!("[{source}]({base}): {page}"),
    })
}

fn cell_text(text: &str) -> String {
    format!(
        "`{}`",
        text.replace('|', "\\|")
            .replace('`', "'")
            .replace('\t', "\\t")
    )
}

#[test]
fn matrix() {
    let (mut passed, mut gaps, mut failures) = (0, 0, Vec::new());
    let mut rows = String::new();
    for case in CASES {
        let mut engine = AlacrittyEngine::new(4, 10);
        engine.set_toasts(true);
        let mut replies = Vec::new();
        engine.feed(case.bytes, &mut replies);
        REPLIES.set(replies);
        let shown = (case.observe)(&mut engine);
        let status = match (shown == case.expected, case.gap) {
            (true, None) => {
                passed += 1;
                "pass".to_string()
            }
            (false, Some(issue)) => {
                gaps += 1;
                format!("gap [#{issue}](https://github.com/Rabbit-Creators/PinFold/issues/{issue})")
            }
            (true, Some(issue)) => {
                failures.push(format!("{}: passes now; drop gap #{issue}", case.name));
                continue;
            }
            (false, None) => {
                failures.push(format!(
                    "{}: expected {:?}, got {shown:?}",
                    case.name, case.expected
                ));
                continue;
            }
        };
        let _ = writeln!(
            rows,
            "| {} | {} | {} | {} | {} | {status} | {} |",
            case.area,
            case.name,
            cell_text(&bytes_shown(case.bytes)),
            cell_text(case.expected),
            cell_text(&shown),
            reference(case.reference).unwrap_or_else(|| panic!("no {:?}", case.reference))
        );
    }
    assert!(failures.is_empty(), "{failures:#?}");

    let matrix = format!(
        "# VT conformance matrix\n\n\
         Generated by `crates/pinfold-core/tests/vt_conformance.rs`; do not edit by hand. Each case\n\
         feeds its bytes to a fresh 4 × 10 engine and compares what PinFold shows with the result\n\
         the reference documents. `cargo test` fails when this file is stale, a passing case\n\
         regresses, or a case fails without a known-gap issue. To rewrite it, run\n\
         `PINFOLD_UPDATE_CONFORMANCE=1 cargo test -p pinfold-core --test vt_conformance`.\n\n\
         Screens are the rows the window draws, without trailing spaces, between bars; a wide\n\
         character's second cell is a space. Cursors are `row,column` from 0.\n\
         esctest2 runs as well, through `tests/conformance/esctest.sh`.\n\n\
         **{passed} pass, {gaps} known gaps, {} cases.**\n\n\
         | Area | Case | Bytes | Expected | PinFold | Status | Reference |\n\
         | --- | --- | --- | --- | --- | --- | --- |\n{rows}",
        CASES.len()
    );
    if std::env::var_os("PINFOLD_UPDATE_CONFORMANCE").is_some() {
        std::fs::write(MATRIX, &matrix).unwrap();
    }
    let committed = std::fs::read_to_string(MATRIX).unwrap_or_default();
    assert!(
        committed == matrix,
        "docs/design/vt-conformance.md is stale; rerun with PINFOLD_UPDATE_CONFORMANCE=1"
    );
}
