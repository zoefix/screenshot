//! Translates 60 pictures of which every text is known, and measures what people would notice (`spec/TRANSLATION.md`,
//! section 14): ten kinds of screens, each of them in six ways from one language into another.
//!
//! `pictures <folder> <path of screenshot-reader.exe> [loud] [scale=<pixels per point>] [<scenes>]...`
//!
//! The pictures are drawn with the same fonts as the translations. The program that is checked is the real one, and
//! runs once for every picture. What it asks for comes from a service in this process that knows what every text means.
//!
//! With `loud` it also says which texts are wrong, and writes the pictures before and after into the folder. Ends with
//! 1 when something is not good enough, and with 2 when it could not find out.

mod attempt;
mod canvas;
mod desktop;
mod files;
mod icons;
mod judge;
mod memory;
mod pages;
mod programs;
mod ruler;
mod scene;
mod service;
mod sheet;

use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;
use std::{env, fs};

use screenshot_lettering::{DirectWrite, Family, Font, Fonts, SystemFonts};
use screenshot_reading::Picture;

use crate::attempt::Attempt;
use crate::canvas::Canvas;
use crate::judge::{Judge, MOST_DISTANCE, Score, shown};
use crate::scene::{Known, Scene, Way};
use crate::service::Service;

/// Sharp displays have two pixels for every point, like those of a Mac.
const USUAL_SCALE: f64 = 2.0;
/// No display has fewer or more of them.
const SCALES: RangeInclusive<f64> = 0.5..=8.0;
/// The limits of the specification. Nothing is said about reading, which takes the whole time on a slow computer.
const LEAST_SHARE: f64 = 98.0;
const MOST_SECONDS: f64 = 1.5;
const COLUMNS: [&str; 10] =
    ["found", "left", "off by", "outside", "changed", "cut off", "read", "first", "all", "memory"];

struct Check {
    fonts: Arc<SystemFonts>,
    letterer: DirectWrite,
    service: Service,
    reader: PathBuf,
    folder: PathBuf,
    is_loud: bool,
    scale: f64,
}

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [folder, reader, others @ ..] = arguments.as_slice() else {
        eprintln!("usage: pictures <folder> <path of screenshot-reader.exe> [loud] [scale=<number>] [<scenes>]...");
        return ExitCode::from(2);
    };
    match run(Path::new(folder), Path::new(reader), others) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(problem) => {
            eprintln!("failed: {problem}");
            ExitCode::from(2)
        }
    }
}

/// Returns whether everything is within its limits.
fn run(folder: &Path, reader: &Path, others: &[String]) -> Result<bool, String> {
    let scenes = Scene::all();
    let is_named = |scene: &Scene| others.contains(&scene.short_name());
    let has_names = scenes.iter().any(is_named);
    let is_known = |word: &str| {
        word == "loud" || word.starts_with("scale=") || scenes.iter().any(|scene| scene.short_name() == word)
    };
    if let Some(word) = others.iter().find(|word| !is_known(word)) {
        return Err(format!("nobody knows what {word} is"));
    }
    let fonts = Arc::new(SystemFonts::default());
    if fonts.strip("Aurora", "en", &Font::new(Family::Interface, 13.0)).is_none() {
        return Err("there are no fonts, so this only works on Windows".into());
    }
    let scale = others.iter().find_map(|word| word.strip_prefix("scale="));
    let scale = scale.map_or(Some(USUAL_SCALE), |number| number.parse().ok());
    let scale = scale.filter(|scale| SCALES.contains(scale)).ok_or("the scale is no number that makes sense")?;
    let check = Check {
        letterer: DirectWrite::with(fonts.clone()),
        fonts,
        service: Service::start().map_err(|error| format!("the service does not start: {error}"))?,
        reader: reader.to_owned(),
        folder: folder.to_owned(),
        is_loud: others.iter().any(|word| word == "loud"),
        scale,
    };
    if check.is_loud {
        fs::create_dir_all(folder).map_err(|error| format!("there is no folder: {error}"))?;
    }

    println!("{}", row("", "", COLUMNS.map(str::to_owned)));
    let mut total = Score::default();
    for scene in scenes.iter().filter(|scene| !has_names || is_named(scene)) {
        let mut together = Score::default();
        for way in Way::ALL {
            let (score, remarks) =
                check.judge(scene, way).map_err(|problem| format!("{}, {}: {problem}", scene.name, way.name()))?;
            println!("{}", row(scene.name, way.name(), values(&score)));
            for remark in remarks.iter().filter(|_| check.is_loud) {
                println!("    {remark}");
            }
            together.add(&score);
        }
        println!("{}\n", row(scene.name, "together", values(&together)));
        total.add(&together);
    }
    println!("{}", row("all scenes", "together", values(&total)));
    Ok(is_good(&total))
}

impl Check {
    /// What a scene looks like, and what is on it. Without its texts there is only the background.
    fn draw(&self, scene: &Scene, way: Way, has_text: bool) -> Canvas<'_> {
        let mut canvas = Canvas::new(&*self.fonts, scene.size, self.scale, way, has_text);
        (scene.draw)(&mut canvas);
        canvas
    }

    fn judge(&self, scene: &Scene, way: Way) -> Result<(Score, Vec<String>), String> {
        let (before, known, phrases) = self.draw(scene, way, true).into_parts();
        let (blank, ..) = self.draw(scene, way, false).into_parts();
        self.service.expect(&phrases);
        let picture = || before.picture().ok_or("the scene has no size");
        let attempt = Attempt::new(&self.reader, picture()?, way.target(), self.service.port)?;

        let after = shown(&before, &attempt.pieces);
        let judge = Judge {
            fonts: &*self.fonts,
            known: &known,
            target: way.target(),
            page: &attempt.page,
            pieces: &attempt.pieces,
            before: &before,
            after: &after,
            blank: &blank,
        };
        let (score, found) = judge.judge();
        let mut remarks = [attempt.problems.clone(), found].concat();
        if self.is_loud {
            remarks.extend(self.compare_looks(&attempt, &known, &picture()?)?);
            let name = format!("{}-{}.png", scene.short_name(), way.short_name());
            let file = self.folder.join(name);
            files::write(&file, &before, &after).map_err(|error| format!("cannot write a picture: {error}"))?;
        }
        let Attempt { read, first, all, memory, .. } = attempt;
        Ok((Score { read, first, all, memory, ..score }, remarks))
    }

    /// Where the letters of an original were taken for larger or heavier ones than they are. That is no mistake that
    /// anybody counts, but it is the reason for most others.
    fn compare_looks(&self, attempt: &Attempt, known: &[Known], picture: &Picture) -> Result<Vec<String>, String> {
        let start = Instant::now();
        let looks = self.letterer.looks(picture, &attempt.page).map_err(|problem| format!("{problem:?}"))?;
        let mut remarks = vec![format!("measured in {:.2} seconds", start.elapsed().as_secs_f64())];
        for look in looks {
            let block = attempt.page.blocks.iter().find(|block| block.id == look.id);
            let Some(text) = block.and_then(|block| judge::original(block, known)) else { continue };
            let size = text.size / self.scale;
            if (look.size - size).abs() > 0.5 || (look.weight - text.weight).abs() > 100.0 {
                let (seen, heavy) = (look.size, look.weight);
                let Known { text, weight, .. } = text;
                remarks.push(format!("{size} points and {weight} taken for {seen:.1} and {heavy:.0}: {text}"));
            }
        }
        Ok(remarks)
    }
}

// Output

fn values(score: &Score) -> [String; 10] {
    [
        format!("{:.1} %", score.share()),
        score.left.to_string(),
        format!("{:.2} pt", score.distance),
        score.outside.to_string(),
        format!("{} px", score.changed),
        score.cut.to_string(),
        format!("{:.2} s", score.read),
        format!("{:.2} s", score.first),
        format!("{:.2} s", score.all),
        format!("{:.0} MB", score.memory),
    ]
}

fn row(scene: &str, way: &str, values: [String; 10]) -> String {
    let values: String = values.iter().map(|value| format!("{value:>10}")).collect();
    format!("{scene:<22}{way:<19}{values}")
}

/// Compares everything with the limits of the specification.
fn is_good(total: &Score) -> bool {
    let results = [
        check("lines found", format!("{:.1} %", total.share()), "at least 98 %", total.share() >= LEAST_SHARE),
        check(
            "distance from the original",
            format!("{:.2} points", total.distance),
            "at most 1.5 points",
            total.distance <= MOST_DISTANCE,
        ),
        check("translations outside of their place", total.outside.to_string(), "none", total.outside == 0),
        check("changed pixels in what has to stay", total.changed.to_string(), "none", total.changed == 0),
        check(
            "first translations once the text is known",
            format!("{:.2} seconds", total.first),
            "at most 1.5 seconds",
            total.first <= MOST_SECONDS,
        ),
    ];
    results.iter().all(|is_fine| *is_fine)
}

fn check(name: &str, value: String, limit: &str, is_fine: bool) -> bool {
    println!("{} {name}: {value} (limit: {limit})", if is_fine { "ok  " } else { "FAIL" });
    is_fine
}
