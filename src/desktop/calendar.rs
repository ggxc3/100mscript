//! Optional Slovak calendar alongside the keyboard-editable date.
use super::*;
use gpui_kit::component::popover::Popover;
use jiff::{ToSpan, civil::Date};

const MONTHS: [&str; 12] = [
    "Január",
    "Február",
    "Marec",
    "Apríl",
    "Máj",
    "Jún",
    "Júl",
    "August",
    "September",
    "Október",
    "November",
    "December",
];

fn cells(month: Date) -> impl Iterator<Item = Option<Date>> {
    let offset = month.first_of_month().weekday().to_monday_zero_offset();
    (0..42).map(move |i| {
        let day = i - offset + 1;
        Date::new(month.year(), month.month(), day).ok()
    })
}

impl Desktop {
    pub(super) fn date_field(&self, id: usize, field: &Field, cx: &Cx) -> impl IntoElement {
        let month = self
            .calendar
            .filter(|(open, _)| *open == id)
            .map(|(_, m)| m);
        let selected = engine::local_date(&value(field, cx));
        let picker = Popover::new(("date-picker", id))
            .open(month.is_some())
            .on_open_change(cx.listener(move |app, open: &bool, _, cx| {
                if *open && !app.locked() {
                    let date = selected.unwrap_or_else(|| jiff::ZonedDateTime::now().date());
                    app.calendar = Some((id, date.first_of_month()));
                } else if app.calendar.is_some_and(|(x, _)| x == id) {
                    app.calendar = None;
                }
                cx.notify();
            }))
            .trigger(
                tool(("pick-date", id), Glyph::Calendar, "Vybrať dátum")
                    .small()
                    .disabled(self.locked()),
            )
            .when_some(month, |v, month| {
                v.child(self.month(id, month, selected, field, cx))
            });
        row()
            .gap_1()
            .child(
                div().min_w_0().flex_1().child(
                    Input::new(field)
                        .id(("date-input", id))
                        .aria_label(format!(
                            "Dátum {} · interval {}",
                            if id.is_multiple_of(2) { "od" } else { "do" },
                            id / 2 + 1
                        ))
                        .disabled(self.locked()),
                ),
            )
            .child(picker)
    }

    fn month(&self, id: usize, month: Date, selected: Option<Date>, field: &Field, cx: &Cx) -> Div {
        let p = Palette::new(cx);
        let delta = |dir: i32, glyph, hint: &'static str| {
            let target = month
                .checked_add(dir.months())
                .ok()
                .filter(|d| d.year() >= 0);
            tool(("month", usize::from(dir > 0)), glyph, hint)
                .small()
                .disabled(target.is_none())
                .on_click(cx.listener(move |app, _, _, cx| {
                    app.calendar = target.map(|date| (id, date));
                    cx.notify();
                }))
        };
        let mut cal = col()
            .w(px(238.))
            .gap_1()
            .child(
                row()
                    .child(delta(-1, Glyph::ChevronLeft, "Predchádzajúci mesiac"))
                    .child(spring())
                    .child(label(format!(
                        "{} {}",
                        MONTHS[month.month() as usize - 1],
                        month.year()
                    )))
                    .child(spring())
                    .child(delta(1, Glyph::ChevronRight, "Nasledujúci mesiac")),
            )
            .child(
                row().children(
                    ["Po", "Ut", "St", "Št", "Pi", "So", "Ne"]
                        .map(|d| note(d, p).text_center().w(px(34.)).text_size(px(12.))),
                ),
            );
        let mut days = cells(month);
        for _ in 0..6 {
            let mut week = row();
            for date in days.by_ref().take(7) {
                let mut cell = div().w(px(34.)).h(px(28.));
                if let Some(date) = date {
                    let field = field.clone();
                    let text = date.strftime("%d.%m.%Y").to_string();
                    cell = cell.child(
                        Button::new(("day", date.day() as usize))
                            .small()
                            .when_else(selected == Some(date), |b| b.primary(), |b| b.ghost())
                            .w_full()
                            .h_full()
                            .label(date.day().to_string())
                            .accessibility_label(text.clone())
                            .on_click(cx.listener(move |app, _, window, cx| {
                                app.calendar = None;
                                if value(&field, cx) != text
                                    && let Some(interval) = app.timings.get_mut(id / 2)
                                {
                                    interval.confirmed = None;
                                }
                                field.update(cx, |f, cx| f.set_value(text.clone(), window, cx));
                                app.change(cx);
                            })),
                    );
                }
                week = week.child(cell);
            }
            cal = cal.child(week);
        }
        cal
    }
}

#[test]
fn calendar_starts_on_monday_and_includes_leap_days_and_sixth_weeks() {
    let feb: Vec<_> = cells(Date::new(2024, 2, 1).unwrap()).collect();
    assert_eq!(feb.iter().flatten().count(), 29);
    assert_eq!(feb[3].unwrap().day(), 1);
    let march: Vec<_> = cells(Date::new(2026, 3, 5).unwrap()).collect();
    assert_eq!(march[6].unwrap().day(), 1);
    assert_eq!(march[36].unwrap().day(), 31);
}
