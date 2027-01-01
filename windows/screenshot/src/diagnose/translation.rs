//! Has a page translated right where it is. Nobody is asked but a few lines in here, which speak like a program with a
//! model on this computer, and always say the same.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::thread::{self, sleep};
use std::time::Duration;

use screenshot_settings::{Settings, TranslationEngine, key};
use serde_json::{Value, json};
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_C, VK_CONTROL, VK_ESCAPE, VK_MENU, VK_SHIFT, VK_T};

use super::hand::{chord, click, drag, hold, move_to, press, press_hot_key};
use super::pins::{area, differences, look};
use super::reading::{Page, READER, WIDTH, copied_text, reader};
use super::stage;
use super::watched::Watched;
use crate::app::CLASS;
use crate::geometry::{Area, Point};
use crate::monitors::Monitor;
use crate::reading::CARD;

type Done<T = ()> = Result<T, String>;

/// What the program with the model is called in the settings.
const SERVICE: &str = "lmstudio";
/// What it says about the first text, and about the second one.
const TRANSLATIONS: [&str; 2] = ["這台電腦看得懂文字", "內容不會外流，也不需要帳號"];
/// More than any request about this page has, in bytes, and more than any line in front of it.
const LARGEST: u64 = 64 << 20;
const LONGEST_LINE: u64 = 16 << 10;
/// How long it waits for the rest of a request.
const PATIENCE: Duration = Duration::from_secs(10);
/// Until something has moved or vanished for sure.
const MOMENT: Duration = Duration::from_millis(600);

/// The part of the page with both texts in English, and the line with the first of them. In points, from its upper left
/// corner: left, top, right and bottom.
const SELECTED: [f32; 4] = [6.0, 6.0, WIDTH - 6.0, 100.0];
const LINE: [f32; 4] = [20.0, 18.0, 400.0, 58.0];
/// A place in there without any text.
const EMPTY: (f32, f32) = (WIDTH - 40.0, 30.0);

/// The program that is checked asks the one in here. Nothing leaves this computer.
pub fn prepare(settings: &mut Settings) -> io::Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let port = listener.local_addr()?.port();
    // It ends with this process.
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            thread::spawn(move || answer(stream));
        }
    });
    settings.set(&key::TRANSLATE_ENGINE, TranslationEngine::Local);
    settings.set(&key::TRANSLATE_TARGET, "zh-Hant".to_owned());
    settings.set(&key::LOCAL_SERVICE, SERVICE.to_owned());
    settings.set(&key::model_endpoint(SERVICE), format!("http://{}:{port}/v1", Ipv4Addr::LOCALHOST));
    settings.set(&key::model_protocol(SERVICE), Some("chat".to_owned()));
    settings.set(&key::model(SERVICE), json!({ "id": "stand-in", "name": "Stand-in" }).to_string());
    Ok(())
}

fn answer(mut stream: TcpStream) -> io::Result<()> {
    stream.set_read_timeout(Some(PATIENCE))?;
    let mut request = BufReader::new(stream.try_clone()?);
    let mut length = 0;
    loop {
        let mut line = String::new();
        if request.by_ref().take(LONGEST_LINE).read_line(&mut line)? == 0 {
            return Ok(());
        }
        match line.split_once(':') {
            Some((name, value)) if name.eq_ignore_ascii_case("content-length") => {
                length = value.trim().parse().unwrap_or(0);
            }
            _ if line.trim().is_empty() => break,
            _ => {}
        }
    }
    let mut body = Vec::new();
    request.take(LARGEST.min(length)).read_to_end(&mut body)?;
    let reply = reply(&body).to_string();
    let head = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}", reply.len());
    write!(stream, "{head}\r\nConnection: close\r\n\r\n{reply}")?;
    stream.flush()
}

/// What a model says that gets such a request, all of it at once: for every text one of the translations, by its number.
fn reply(request: &[u8]) -> Value {
    let request: Value = serde_json::from_slice(request).unwrap_or_default();
    let contents = request["messages"].as_array().into_iter().flatten().map(|message| &message["content"]);
    // A text, or a list with texts and pictures.
    let texts = contents.flat_map(|content| {
        let parts = content.as_array().into_iter().flatten().filter_map(|part| part["text"].as_str());
        content.as_str().into_iter().chain(parts)
    });
    let blocks = texts.filter_map(|text| serde_json::from_str::<Value>(text).ok());
    let blocks = blocks.filter_map(|material| material["blocks"].as_array().cloned()).flatten();
    let translate = |(block, text): (Value, &&str)| json!({ "id": block["id"], "text": text });
    let items: Vec<Value> = blocks.zip(TRANSLATIONS.iter().cycle()).map(translate).collect();
    let message = json!({ "role": "assistant", "content": json!({ "items": items }).to_string() });
    json!({ "object": "chat.completion", "choices": [{ "index": 0, "message": message, "finish_reason": "stop" }] })
}

/// How many pixels are as dark as letters are on paper.
fn dark(pixels: &[[u8; 3]]) -> usize {
    pixels.iter().filter(|pixel| pixel.iter().all(|&part| part < 110)).count()
}

/// Everything that the steps need.
struct Round<'a> {
    index: usize,
    monitor: &'a Monitor,
    page: Page,
    app: &'a Watched,
    copies: bool,
    pictures: Option<&'a Path>,
}

/// `index` is the number of the monitor. Without `copies` the clipboard stays as it is.
pub fn check(index: usize, monitor: &Monitor, app: &Watched, pictures: Option<&Path>, copies: bool) -> Done {
    if reader()?.is_none() {
        println!("there is nothing that could translate next to this program");
        return Ok(());
    }
    // At the end the system gives the keyboard to some other window, which comes to the front then. Once that has
    // happened, the screen looks the same before and after.
    move_to(monitor.place.middle());
    app.forget();
    press_hot_key();
    app.wait(&format!("shown {index} "))?;
    press(VK_ESCAPE);
    app.wait("hidden")?;
    app.wait("prepared")?;
    sleep(MOMENT);
    let round = Round { index, monitor, page: Page::open(monitor)?, app, copies, pictures };
    let (selected, line) = (round.on_page(SELECTED), round.on_page(LINE));
    let surroundings = selected.grown(round.pixels(30.0));
    let (original, before, helpers) = (look(line)?, look(surroundings)?, app.helpers(READER)?);

    let count = round.translate(selected)?;
    let translated = look(line)?;
    round.keep("translation")?;
    let changed = differences(&original, &translated);
    if changed * 100 < original.len() {
        return Err(format!("only {changed} of {} pixels of the first line have changed", original.len()));
    }
    if dark(&translated) * 200 < translated.len() {
        return Err("there are no letters where the first line was".into());
    }
    println!("monitor {}: {count} texts were replaced right on the screen", index + 1);

    round.peek(line, &original, &translated)?;
    round.copy(count)?;
    round.look_at_both()?;
    round.open_card(line)?;

    press(VK_ESCAPE);
    app.wait("translation-closed")?;
    let left = app.helpers(READER)?;
    if left.iter().any(|process| !helpers.contains(process)) {
        return Err("the program that translates does not end with the translation".into());
    }
    sleep(MOMENT);
    let wrong = differences(&look(surroundings)?, &before);
    if wrong > 0 {
        return Err(format!("{wrong} pixels are left of the translation"));
    }
    println!("monitor {}: nothing is left of the translation", index + 1);
    Ok(())
}

impl Round<'_> {
    fn pixels(&self, points: f32) -> i32 {
        (points * self.monitor.scale).round() as i32
    }

    fn on_page(&self, [left, top, right, bottom]: [f32; 4]) -> Area {
        let at = |x: f32, y: f32| self.page.place.origin().moved(self.pixels(x), self.pixels(y));
        Area::between(at(left, top), at(right, bottom))
    }

    fn keep(&self, name: &str) -> Done {
        let Some(folder) = self.pictures else { return Ok(()) };
        stage::photograph(self.monitor.place, &folder.join(format!("{} {name}.png", self.index + 1)))
    }

    /// Selects a part of the page and presses the key. Returns how many texts there were to translate.
    fn translate(&self, selected: Area) -> Done<i64> {
        let app = self.app;
        move_to(selected.origin());
        sleep(Duration::from_millis(60));
        app.forget();
        press_hot_key();
        app.wait(&format!("shown {} ", self.index))?;
        stage::wait_for_keyboard(CLASS)?;
        drag(selected.origin(), Point::new(selected.right, selected.bottom), || Ok(()))?;
        sleep(Duration::from_millis(60));
        press(VK_T);
        let place = area(&app.wait("translation ")?)?;
        let sides = |area: Area| [area.left, area.top, area.right, area.bottom];
        // The pixel under the pointer may belong to it or not.
        if sides(place).into_iter().zip(sides(selected)).any(|(one, other)| one.abs_diff(other) > 1) {
            return Err(format!("the translation of {selected:?} lies at {place:?}"));
        }
        // The first time may take longer on a slow computer than the ten seconds that everything else gets.
        let found = app.wait("translation-page ").or_else(|_| app.wait("translation-page "))?;
        let [_, _, count] = found[..] else { return Err("the program said something else".into()) };
        if count == 0 {
            return Err("there is nothing to translate on the page".into());
        }
        let end = app.wait("translation-done ").or_else(|_| app.wait("translation-done "))?;
        if end.last() != Some(&0) {
            self.keep("problem with a translation")?;
            return Err("nobody has translated the page".into());
        }
        // Whoever clicks next to the texts gives the keyboard to the picture, and nothing else happens.
        move_to(self.page.place.origin().moved(self.pixels(EMPTY.0), self.pixels(EMPTY.1)));
        sleep(MOMENT);
        stage::click_for_keyboard(CLASS)?;
        sleep(MOMENT);
        Ok(count)
    }

    /// Alt brings the original back for as long as it is held down, and nothing else happens.
    fn peek(&self, line: Area, original: &[[u8; 3]], translated: &[[u8; 3]]) -> Done {
        let most = original.len() / 200;
        hold(VK_MENU, || {
            sleep(MOMENT);
            self.keep("translation, with Alt")?;
            let wrong = differences(&look(line)?, original);
            if wrong > most { Err(format!("with Alt {wrong} pixels are not those of the original")) } else { Ok(()) }
        })?;
        sleep(MOMENT);
        stage::wait_for_keyboard(CLASS).map_err(|_| "Alt has taken the keyboard away from the translation")?;
        let wrong = differences(&look(line)?, translated);
        if wrong > most {
            return Err(format!("after Alt {wrong} pixels are not those of the translation"));
        }
        println!("monitor {}: Alt shows the original", self.index + 1);
        Ok(())
    }

    fn copy(&self, count: i64) -> Done {
        self.app.forget();
        chord(&[VK_CONTROL, VK_SHIFT, VK_C]);
        self.app.wait("text ")?;
        if !self.copies {
            return Ok(());
        }
        sleep(Duration::from_millis(100));
        let text = copied_text().ok_or("there is no text on the clipboard")?;
        let mut wanted = TRANSLATIONS.iter().take(usize::try_from(count).unwrap_or(0));
        if let Some(missing) = wanted.find(|wanted| !text.contains(**wanted)) {
            return Err(format!("\"{missing}\" is not on the clipboard"));
        }
        println!("monitor {}: the translation is on the clipboard", self.index + 1);
        Ok(())
    }

    /// The original comes out next to the translation, and goes back.
    fn look_at_both(&self) -> Done {
        press(VIRTUAL_KEY(b'3'.into()));
        self.app.wait("translation-view ")?;
        sleep(MOMENT);
        self.keep("translation next to the original")?;
        press(VK_ESCAPE);
        self.app.wait("translation-view ")?;
        sleep(MOMENT);
        Ok(())
    }

    /// A click on a text opens its card, which takes the keyboard. Escape closes only the card.
    fn open_card(&self, line: Area) -> Done {
        move_to(Point::new(line.left + line.width() / 4, line.top + line.height() / 2));
        sleep(MOMENT);
        click();
        let card = area(&self.app.wait("translation-card ")?)?;
        stage::wait_for_keyboard(CARD)?;
        sleep(MOMENT);
        self.keep("card of a translation")?;
        if card.shared_with(line).is_some() {
            return Err("the card covers the text that it is about".into());
        }
        press(VK_ESCAPE);
        self.app.wait("translation-card-closed")?;
        stage::wait_for_keyboard(CLASS).map_err(|_| "the card does not give the keyboard back")?;
        println!("monitor {}: a text has a card", self.index + 1);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_gets_one_of_the_translations() {
        let material = json!({ "target": "zh-Hant", "blocks": [{ "id": 4, "text": "a" }, { "id": 7, "text": "b" }] });
        let parts = json!([{ "type": "text", "text": material.to_string() }, { "type": "image_url" }]);
        for content in [json!(material.to_string()), parts] {
            let request = json!({ "messages": [{ "role": "system", "content": "Hello" }, { "content": content }] });
            let reply = reply(request.to_string().as_bytes());
            let text = reply["choices"][0]["message"]["content"].as_str().unwrap();
            let items: Value = serde_json::from_str(text).unwrap();
            assert_eq!(items["items"][1], json!({ "id": 7, "text": TRANSLATIONS[1] }));
        }
    }
}
