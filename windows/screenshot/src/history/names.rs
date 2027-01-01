//! What files are called that come from the history: as if they had been saved when they were captured.

use screenshot_store::{FileNameContext, render_file_name};

/// Year, month and day, and hour, minute and second, where the user is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    pub date: [u16; 3],
    pub time: [u16; 3],
}

/// The name without an extension. Nobody knows any more which window it was.
pub fn file_name(template: &str, moment: Moment, app: Option<&str>, (width, height): (u32, u32)) -> String {
    let ([year, month, day], [hour, minute, second]) = (moment.date, moment.time);
    let context = FileNameContext {
        date: format!("{year:04}-{month:02}-{day:02}"),
        time: format!("{hour:02}.{minute:02}.{second:02}"),
        app: app.map(str::to_owned),
        window: None,
        width,
        height,
        number: 1,
    };
    render_file_name(template, &context)
}

/// What the menu says about a capture. `name` is that of a program, or of what was captured.
pub fn title(name: &str, moment: &str) -> String {
    // A menu takes a single one of them for a sign that the next letter is to be underlined.
    format!("{} · {moment}", name.replace('&', "&&"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_has_the_date_of_the_capture() {
        let moment = Moment { date: [2026, 2, 3], time: [4, 5, 6] };
        let name = |template| file_name(template, moment, Some("Mail"), (1280, 720));
        assert_eq!(name("Screenshot {date} {time}"), "Screenshot 2026-02-03 04.05.06");
        assert_eq!(name("{app} {window} {width}x{height}"), "Mail 1280x720");
    }

    #[test]
    fn the_menu_shows_every_letter() {
        assert_eq!(title("Mail", "14:20"), "Mail · 14:20");
        assert_eq!(title("Q&A", "14:20"), "Q&&A · 14:20");
    }
}
