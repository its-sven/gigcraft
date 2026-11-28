//! Auto-scroll: the chart moves by itself, as fast as the song is long.
//! Used by the stage view and the song view; the speed setting is shared.

/// Points per second: the chart goes by in the song's length (a little is
/// left on screen at the end); without a length, about a line every two
/// seconds.
pub(crate) fn speed(
    content: f32,
    view: f32,
    length_secs: Option<u32>,
    size: f32,
    factor: f32,
) -> f32 {
    let base = match length_secs.filter(|s| *s > 20) {
        Some(secs) => ((content - view * 0.6).max(0.0) / secs as f32).max(4.0),
        None => size * 0.6,
    };
    base * if factor > 0.0 { factor } else { 1.0 }
}

/// Slowest and fastest setting.
pub(crate) const MIN_FACTOR: f32 = 0.5;
pub(crate) const MAX_FACTOR: f32 = 2.0;

/// What the setting means: the time the chart takes to go by ("3:40") when
/// the song has a length, else the speed in percent.
pub(crate) fn describe(factor: f32, length_secs: Option<u32>) -> (&'static str, String) {
    let factor = factor.clamp(MIN_FACTOR, MAX_FACTOR);
    match length_secs.filter(|s| *s > 20) {
        Some(secs) => (
            tr!("Scroll time"),
            gigcraft_model::format_duration((secs as f32 / factor).round() as u32),
        ),
        None => (tr!("Speed"), format!("{:.0}%", factor * 100.0)),
    }
}

/// The speed setting: what it means, and a slider (shared by every view).
pub(crate) fn speed_control(
    ui: &mut egui::Ui,
    factor: &mut f32,
    length_secs: Option<u32>,
    size: f32,
) {
    let (label, value) = describe(*factor, length_secs);
    crate::theme::readout(ui, label, &value, size);
    let mut f = factor.clamp(MIN_FACTOR, MAX_FACTOR);
    let r = ui
        .add_sized(
            [110.0, 18.0],
            egui::Slider::new(&mut f, MIN_FACTOR..=MAX_FACTOR)
                .show_value(false)
                .logarithmic(true),
        )
        .on_hover_text(tr!(
            "How long the chart takes to go by: left slower, right faster. Double-click: as long as the song."
        ));
    let r = crate::named(r, tr!("Scroll speed"));
    if r.double_clicked() {
        f = 1.0;
    }
    *factor = f;
}

/// Auto-scroll state of one scroll area.
#[derive(Debug, Clone, Default)]
pub(crate) struct State {
    /// On: the time of the last frame it moved.
    pub(crate) running: Option<f64>,
    pub(crate) offset: f32,
    pub(crate) view: f32,
    pub(crate) content: f32,
}

impl State {
    pub(crate) fn toggle(&mut self, now: f64) {
        self.running = if self.running.is_some() {
            None
        } else {
            Some(now)
        };
    }

    /// Where the area should be this frame (from wherever it is now, so
    /// scrolling by hand just moves the starting point).
    pub(crate) fn next_offset(
        &self,
        now: f64,
        length_secs: Option<u32>,
        size: f32,
        factor: f32,
    ) -> Option<f32> {
        let last = self.running?;
        let dt = (now - last).clamp(0.0, 0.25) as f32;
        Some(self.offset + speed(self.content, self.view, length_secs, size, factor) * dt)
    }

    /// After the frame: remember the sizes; stop at the end of the chart.
    pub(crate) fn after(&mut self, now: f64, offset: f32, view: f32, content: f32) {
        self.offset = offset;
        if view > 0.0 {
            self.view = view;
        }
        if content > 0.0 {
            self.content = content;
        }
        if self.running.is_some() {
            let end = (self.content - self.view).max(0.0);
            self.running = (offset < end - 0.5).then_some(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_and_stops_at_the_end() {
        // A 3:40 song at double speed goes by in 1:50; without a length, percent.
        assert_eq!(describe(2.0, Some(220)).1, "1:50");
        assert_eq!(describe(1.0, None).1, "100%");
        assert_eq!(describe(9.0, Some(220)).1, "1:50");
        // A 2000 pt chart in a 500 pt window over 200 s: (2000 - 300) / 200.
        assert!((speed(2000.0, 500.0, Some(200), 20.0, 1.0) - 8.5).abs() < 1e-4);
        let mut s = State::default();
        s.after(0.0, 0.0, 500.0, 2000.0);
        s.toggle(0.0);
        let next = s.next_offset(0.1, Some(200), 20.0, 1.0).unwrap();
        assert!(next > 0.0);
        s.after(0.1, next, 500.0, 2000.0);
        assert!(s.running.is_some());
        s.after(0.2, 1500.0, 500.0, 2000.0);
        assert!(s.running.is_none());
    }
}
