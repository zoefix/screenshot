//! Turns the times at which something has happened into times of the movie, from which the pauses are cut out.

/// Times are those of the clock, if nothing else is said.
#[derive(Debug, Default)]
pub struct Timeline {
    start: Option<i64>,
    /// From when until when nothing counted, one after the other.
    breaks: Vec<(i64, i64)>,
    paused: Option<i64>,
}

impl Timeline {
    pub fn has_begun(&self) -> bool {
        self.start.is_some()
    }

    pub fn is_paused(&self) -> bool {
        self.paused.is_some()
    }

    /// Only the first time counts.
    pub fn begin(&mut self, time: i64) {
        self.start.get_or_insert(time);
    }

    pub fn pause(&mut self, time: i64) {
        self.paused.get_or_insert(time);
    }

    pub fn resume(&mut self, time: i64) {
        if let Some(since) = self.paused.take() {
            self.cut(since, time);
        }
    }

    /// Nothing between these two times is in the movie, for example because the computer was asleep.
    pub fn cut(&mut self, from: i64, to: i64) {
        // Before the beginning there is nothing to cut.
        let Some(start) = self.start else { return };
        let from = from.max(start).max(self.breaks.last().map_or(i64::MIN, |last| last.1));
        if from < to && self.paused.is_none_or(|since| from < since) {
            self.breaks.push((from, to));
        }
    }

    /// When something belongs into the movie. None if it is from before the beginning or from a pause.
    pub fn place(&self, time: i64) -> Option<i64> {
        let start = self.start.filter(|start| time >= *start)?;
        let is_cut = self.paused.is_some_and(|since| time >= since)
            || self.breaks.iter().any(|(from, to)| (*from..*to).contains(&time));
        (!is_cut).then(|| time - start - self.skipped(time))
    }

    /// How long the movie is at this time.
    pub fn length(&self, time: i64) -> i64 {
        let time = self.paused.map_or(time, |since| since.min(time));
        self.start.map_or(0, |start| (time - start - self.skipped(time)).max(0))
    }

    /// Of something that lasts, the parts that are in the movie: from when until when.
    pub fn parts(&self, from: i64, to: i64) -> Vec<(i64, i64)> {
        let Some(start) = self.start else { return Vec::new() };
        let (begin, to) = (from.max(start), self.paused.map_or(to, |since| to.min(since)));
        let (mut from, mut parts) = (begin, Vec::new());
        for (since, until) in self.breaks.iter().filter(|(_, until)| *until > begin) {
            parts.push((from, to.min(*since)));
            from = from.max(*until);
        }
        parts.push((from, to));
        parts.retain(|(from, to)| from < to);
        parts
    }

    /// How much was cut out before this time.
    fn skipped(&self, time: i64) -> i64 {
        self.breaks.iter().map(|(from, to)| (time.min(*to) - from).max(0)).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn begins_with_the_first_picture() {
        let mut timeline = Timeline::default();
        assert_eq!((timeline.place(5), timeline.length(5), timeline.parts(0, 9)), (None, 0, vec![]));
        timeline.begin(100);
        timeline.begin(200);
        assert_eq!((timeline.place(99), timeline.place(100), timeline.place(150)), (None, Some(0), Some(50)));
        assert_eq!((timeline.length(90), timeline.length(160)), (0, 60));
        assert_eq!(timeline.parts(90, 110), [(100, 110)]);
    }

    #[test]
    fn pauses_are_not_in_the_movie() {
        let mut timeline = Timeline::default();
        timeline.begin(100);
        timeline.pause(200);
        // What comes late still belongs to the time before the pause.
        assert_eq!((timeline.place(190), timeline.place(200), timeline.length(900)), (Some(90), None, 100));
        assert_eq!(timeline.parts(195, 205), [(195, 200)]);
        timeline.resume(500);
        assert_eq!((timeline.place(190), timeline.place(400), timeline.place(500)), (Some(90), None, Some(100)));
        assert_eq!(timeline.length(510), 110);
        // A long sound that goes on during the pause gets a hole.
        assert_eq!(timeline.parts(150, 600), [(150, 200), (500, 600)]);
        timeline.pause(600);
        timeline.pause(650);
        timeline.resume(700);
        timeline.resume(800);
        assert_eq!((timeline.place(700), timeline.length(700)), (Some(200), 200));
        assert_eq!(timeline.parts(0, 1000), [(100, 200), (500, 600), (700, 1000)]);
    }

    #[test]
    fn a_pause_before_the_beginning_changes_nothing() {
        let mut timeline = Timeline::default();
        timeline.pause(10);
        timeline.resume(20);
        timeline.begin(30);
        assert_eq!(timeline.place(40), Some(10));
    }

    #[test]
    fn other_breaks_count_as_well() {
        let mut timeline = Timeline::default();
        timeline.begin(0);
        timeline.cut(100, 200);
        timeline.cut(150, 250);
        timeline.cut(300, 300);
        assert_eq!((timeline.place(249), timeline.place(250), timeline.length(300)), (None, Some(100), 150));
        timeline.pause(400);
        // That was during the pause.
        timeline.cut(500, 600);
        timeline.resume(700);
        assert_eq!(timeline.length(700), 250);
    }
}
