//! Rune owns focus, selection and undo. Sessions own the raw drafts and results.
use super::metrics::{
    FORM_COL_W, GAP, GAP_BLOCK, GAP_FORM, GAP_HAIRLINE, GAP_TIGHT, PAD_PANEL, PAD_RESULT,
    RADIUS_PANEL,
};
use super::{HEADER, State, Ui};
use rune::{El, ScrollSpec, TextEdit, col, row, text, text_input, tok::type_};
use rustic_calc_app::actions::Action;
use rustic_calc_app::coordinate_session::{
    CoordinateInputField as Coord, CoordinateSession, CoordinateTemplateSelection,
};
use rustic_calc_app::coordinates::catalogue;
use rustic_calc_app::date::{
    DateError, DateField, DateMode, DateOperation, DateOutcome, DateSession,
};
use rustic_calc_app::engine::{Mode, WorksheetKind, format_number};
use rustic_calc_app::i18n::{self, Lang, coordinates};
use rustic_calc_app::unit_session::{
    ConversionResult, DcsLoopError, UnitField, UnitIndex, UnitSession,
};
use rustic_calc_app::units::{Date, format_date};
use rustic_calc_app::worksheet::{WorksheetField, WorksheetSession};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Field {
    Unit(UnitField),
    Date(DateField),
    Sheet(usize, WorksheetField),
    Coordinate(Coord),
    Definition,
}

pub(super) struct Forms {
    units: UnitSession,
    date: DateSession,
    sheets: [WorksheetSession; 4],
    coordinates: CoordinateSession,
    editors: Vec<(Field, TextEdit)>,
    open: Option<&'static str>,
    help: bool,
}

impl Forms {
    pub(super) fn new(today: Date) -> Self {
        use WorksheetKind::*;
        let units = UnitSession::new();
        let date = DateSession::new(today);
        let sheets = [Mortgage, VehicleLease, FuelMpg, FuelL100].map(WorksheetSession::new);
        let coordinates = CoordinateSession::new();

        // Slots never move. An edit event always goes to the same draft, even if
        // a mode switch or a change of solve target has hidden the field.
        let unit_fields = [
            UnitField::Value,
            UnitField::LoopVoltage,
            UnitField::LoopCurrentMa,
        ];
        let date_fields = [
            DateField::From,
            DateField::To,
            DateField::Years,
            DateField::Months,
            DateField::Days,
        ];
        let coordinate_fields = [Coord::Latitude, Coord::Longitude, Coord::Height];
        let sheet_fields: usize = sheets.iter().map(|sheet| sheet.fields().len()).sum();
        let count =
            unit_fields.len() + date_fields.len() + coordinate_fields.len() + sheet_fields + 1;
        let mut editors = Vec::with_capacity(count);
        for field in unit_fields {
            editors.push((Field::Unit(field), TextEdit::new(units.text(field))));
        }
        for field in date_fields {
            editors.push((Field::Date(field), TextEdit::new(date.text(field))));
        }
        for (i, sheet) in sheets.iter().enumerate() {
            for &field in sheet.fields() {
                editors.push((
                    Field::Sheet(i, field),
                    TextEdit::new(sheet.text(field).unwrap()),
                ));
            }
        }
        for field in coordinate_fields {
            editors.push((
                Field::Coordinate(field),
                TextEdit::new(coordinates.text(field)),
            ));
        }
        editors.push((Field::Definition, TextEdit::new(coordinates.definition())));
        Self {
            units,
            date,
            sheets,
            coordinates,
            editors,
            open: None,
            help: false,
        }
    }

    fn slot(&self, field: Field) -> usize {
        self.editors
            .iter()
            .position(|(id, _)| *id == field)
            .expect("registered form field")
    }

    fn sync(&mut self, slot: usize) {
        let (field, editor) = &self.editors[slot];
        let value = editor.text.clone();
        match *field {
            Field::Unit(id) => self.units.set_text(id, value),
            Field::Date(id) => self.date.set_text(id, value),
            Field::Sheet(i, id) => {
                self.sheets[i].set_text(id, value);
            }
            Field::Coordinate(id) => self.coordinates.set_text(id, value),
            Field::Definition => self.coordinates.set_definition(value),
        }
    }

    fn load_definition(&mut self) {
        // A template's undo history must never leak into a different template.
        let slot = self.slot(Field::Definition);
        self.editors[slot]
            .1
            .replace_text(self.coordinates.definition());
    }

    fn sheet_index(&self, kind: WorksheetKind) -> usize {
        self.sheets
            .iter()
            .position(|sheet| sheet.kind() == kind)
            .expect("registered worksheet")
    }

    pub(super) fn dismiss(&mut self) -> bool {
        let was_open = self.help || self.open.is_some();
        self.open = None;
        self.help = false;
        was_open
    }

    pub(super) fn apply(&mut self, mode: Mode, action: Action) {
        self.open = None;
        match (mode, action) {
            (Mode::DateCalculation, Action::Calculate) => self.date.calculate(),
            (Mode::Worksheet(kind), Action::Calculate) => {
                let index = self.sheet_index(kind);
                let _ = self.sheets[index].calculate();
            }
            (Mode::Coordinates, Action::Calculate) if !self.help => {
                let _ = self.coordinates.calculate();
            }
            (Mode::Coordinates, Action::CoordinateInfo) => self.help = !self.help,
            (Mode::Coordinates, Action::CoordinateReset) => {
                self.coordinates.reset_definition();
                self.load_definition();
            }
            _ => {}
        }
    }

    pub(super) fn view(&self, mode: Mode, lang: Lang, ui: Ui, grouping: bool) -> El {
        match mode {
            Mode::UnitConversion => self.unit_view(lang, ui, grouping),
            Mode::DateCalculation => self.date_view(lang, ui),
            Mode::Worksheet(kind) => self.sheet_view(self.sheet_index(kind), lang, ui, grouping),
            Mode::Coordinates if self.help => help_view(lang, ui),
            Mode::Coordinates => self.coordinate_view(lang, ui),
            _ => unreachable!("calculator modes have their own keypad"),
        }
    }

    fn editor(&self, field: Field, label: &str, ui: Ui) -> El {
        let slot = self.slot(field);
        let input = text_input(&self.editors[slot].1, type_::BODY.lh(18.0))
            .key(format!("field-{field:?}"))
            .label(label)
            .w_full()
            .min_w(0.0)
            .padding(PAD_RESULT)
            .radius(RADIUS_PANEL)
            .border(1.0, ui.colors.card_border)
            .fill(ui.colors.card)
            .focus_ring(1.5, 0.0, ui.accent)
            .focus_ring_always()
            .color(ui.colors.text)
            .on_edit(move |s: &mut State| &mut s.forms.editors[slot].1)
            .on_input_change(move |s: &mut State, _| s.forms.sync(slot))
            .on_submit(|s: &mut State, _| s.apply(Action::Calculate));
        let input = if field == Field::Definition {
            input.wrap().min_h(3.0 * 18.0 + 2.0 * PAD_RESULT)
        } else {
            input.single_line().h(18.0 + 2.0 * PAD_RESULT)
        };
        col()
            .gap(GAP_TIGHT)
            .min_w(0.0)
            .child(caption(ui, label))
            .child(input)
    }

    // Expand in the form's flow so the surrounding scroll view also works in
    // short windows. Only the open selector constructs its list of buttons.
    fn picker(
        &self,
        ui: Ui,
        key: &'static str,
        selected: usize,
        items: impl Iterator<Item = impl AsRef<str>> + Clone,
        select: impl Fn(&mut Forms, usize) + Copy + 'static,
    ) -> El {
        let label = items.clone().nth(selected).expect("current selection");
        let open = self.open == Some(key);
        let button = ui.button(
            key,
            &format!("{}  {}", label.as_ref(), if open { "▴" } else { "▾" }),
            open,
            move |s| {
                s.forms.open = (!open).then_some(key);
            },
        );
        if !open {
            return button;
        }
        let count = items.clone().take(5).count() as f32;
        let list = col()
            .key(format!("{key}-list"))
            .h(count * HEADER + (count - 1.0) * GAP_HAIRLINE)
            .gap(GAP_HAIRLINE)
            .scroll(ScrollSpec::default())
            .children(items.enumerate().map(|(index, item)| {
                ui.button(
                    &format!("{key}-{index}"),
                    item.as_ref(),
                    index == selected,
                    move |s| {
                        s.forms.open = None;
                        if selected != index {
                            select(&mut s.forms, index);
                        }
                    },
                )
            }));
        col().gap(GAP_TIGHT).child(button).child(list)
    }

    fn unit_view(&self, lang: Lang, ui: Ui, grouping: bool) -> El {
        let t = lang.text();
        let units = &self.units;
        let category = self.picker(
            ui,
            "category",
            units.category_index(),
            units
                .categories()
                .iter()
                .map(|item| i18n::category(lang, item.name)),
            |forms, i| {
                let id = forms.units.categories()[i].id;
                let _ = forms.units.select_category(id);
            },
        );
        let names = units
            .category()
            .units
            .iter()
            .map(|unit| i18n::unit(lang, unit.name));
        let from = self.picker(
            ui,
            "unit-from",
            units.from_index().get(),
            names.clone(),
            |forms, i| {
                let _ = forms.units.select_from(UnitIndex::new(i));
            },
        );
        let to = self.picker(ui, "unit-to", units.to_index().get(), names, |forms, i| {
            let _ = forms.units.select_to(UnitIndex::new(i));
        });
        let number = |value| format_number(value, grouping);
        let conversion = match units.conversion_result() {
            ConversionResult::Empty => "—".into(),
            ConversionResult::InvalidInput => t.field_number.to_owned(),
            ConversionResult::Value(value) => number(value),
        };
        let mut body = col()
            .w_full()
            .gap(GAP_BLOCK)
            .child(caption(ui, t.unit_title))
            .child(category)
            .child(
                row()
                    .gap(GAP_BLOCK)
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(GAP)
                            .child(from)
                            .child(self.editor(Field::Unit(UnitField::Value), t.from, ui)),
                    )
                    .child(col().grow(1.0).min_w(0.0).gap(GAP).child(to).child(
                        col().gap(GAP_TIGHT).child(caption(ui, t.to)).child(answer(
                            ui,
                            "unit-result",
                            conversion,
                        )),
                    )),
            );
        if let Some(result) = units.dcs_loop_result() {
            let output = match result {
                Ok(v) => format!(
                    "R = {} Ω   ·   P = {} W\nE24 = {} Ω   ·   I = {} mA   ·   ≥ {} W",
                    number(v.resistance),
                    number(v.power),
                    number(v.standard_resistance),
                    number(v.actual_current_ma),
                    number(v.recommended_wattage)
                ),
                Err(DcsLoopError::InvalidVoltage | DcsLoopError::InvalidCurrent) => {
                    t.field_number.into()
                }
                Err(DcsLoopError::NonPositiveVoltage | DcsLoopError::NonPositiveCurrent) => {
                    t.loop_positive_values.into()
                }
                Err(DcsLoopError::OutOfRange) => t.error_unable.into(),
            };
            body = body
                .child(caption(ui, t.dcs_loop_title))
                .child(
                    row()
                        .gap(GAP_BLOCK)
                        .child(
                            self.editor(
                                Field::Unit(UnitField::LoopVoltage),
                                t.dcs_loop_voltage,
                                ui,
                            )
                            .grow(1.0),
                        )
                        .child(
                            self.editor(
                                Field::Unit(UnitField::LoopCurrentMa),
                                t.dcs_loop_current,
                                ui,
                            )
                            .grow(1.0),
                        ),
                )
                .child(answer(ui, "form-result", output));
        }
        body
    }

    fn date_view(&self, lang: Lang, ui: Ui) -> El {
        let t = lang.text();
        let shift = self.date.mode() == DateMode::Shift;
        let mut body = col()
            .w_full()
            .gap(GAP_BLOCK)
            .child(caption(ui, t.date_title))
            .child(ui.button("difference", t.date_diff_mode, !shift, |s| {
                s.forms.date.set_mode(DateMode::Difference)
            }))
            .child(ui.button("shift", t.date_shift_mode, shift, |s| {
                s.forms.date.set_mode(DateMode::Shift)
            }))
            .child(self.editor(Field::Date(DateField::From), t.from, ui));
        if shift {
            let add = self.date.operation() == DateOperation::Add;
            body = body
                .child(
                    row()
                        .gap(GAP_FORM)
                        .child(
                            ui.button("add", t.add, add, |s| {
                                s.forms.date.set_operation(DateOperation::Add)
                            })
                            .grow(1.0),
                        )
                        .child(
                            ui.button("subtract", t.subtract, !add, |s| {
                                s.forms.date.set_operation(DateOperation::Subtract)
                            })
                            .grow(1.0),
                        ),
                )
                .child(
                    row().gap(GAP_BLOCK).children(
                        [
                            (DateField::Years, t.years),
                            (DateField::Months, t.months),
                            (DateField::Days, t.days),
                        ]
                        .into_iter()
                        .map(|(field, name)| self.editor(Field::Date(field), name, ui).grow(1.0)),
                    ),
                );
        } else {
            body = body.child(self.editor(Field::Date(DateField::To), t.to, ui));
        }
        body = body.child(calculate(ui, lang));
        if let Some(result) = self.date.result() {
            let output = match result {
                Ok(DateOutcome::Difference {
                    years,
                    months,
                    weeks,
                    days,
                    total_days,
                }) => format!(
                    "{}\n{}: {total_days} {}",
                    i18n::date_parts(lang, years, months, weeks, days),
                    t.diff_days,
                    t.days_suffix
                ),
                Ok(DateOutcome::Shifted(date)) => {
                    format!("{}: {}", t.result_date, format_date(date))
                }
                Err(DateError::InvalidDate(_)) => t.invalid_date.into(),
                Err(DateError::InvalidOffset(_)) => t.field_nonnegative_integer.into(),
                Err(DateError::OutOfBounds) => t.date_out_of_bound.into(),
            };
            body = body.child(answer(ui, "form-result", output));
        }
        body
    }

    fn sheet_view(&self, index: usize, lang: Lang, ui: Ui, grouping: bool) -> El {
        let sheet = &self.sheets[index];
        let targets = sheet.target_options();
        let target = targets.iter().position(|&id| id == sheet.target()).unwrap();
        let mut body = col()
            .w_full()
            .gap(GAP_BLOCK)
            .child(caption(ui, lang.text().worksheet_title))
            .child(self.picker(
                ui,
                "solve-for",
                target,
                targets.iter().map(|field| field.label(lang)),
                move |forms, i| {
                    forms.sheets[index].set_target(targets[i]);
                },
            ));
        let mut inputs = sheet
            .fields()
            .iter()
            .copied()
            .filter(|&id| id != sheet.target());
        while let Some(first) = inputs.next() {
            let mut fields = row().gap(GAP_BLOCK).child(
                self.editor(Field::Sheet(index, first), first.label(lang), ui)
                    .grow(1.0),
            );
            if let Some(second) = inputs.next() {
                fields = fields.child(
                    self.editor(Field::Sheet(index, second), second.label(lang), ui)
                        .grow(1.0),
                );
            }
            body = body.child(fields);
        }
        body = body.child(calculate(ui, lang));
        if let Some(result) = sheet.result() {
            let output = match result {
                Ok(value) => format!(
                    "{}: {}",
                    value.target.label(lang),
                    format_number(value.value, grouping)
                ),
                Err(error) => error.display(lang),
            };
            body = body.child(answer(ui, "form-result", output));
        }
        body
    }

    fn coordinate_view(&self, lang: Lang, ui: Ui) -> El {
        let t = coordinates::text(lang);
        let session = &self.coordinates;
        let regions = CoordinateSession::regions();
        let region = regions
            .iter()
            .position(|item| item.id == session.region().as_str())
            .unwrap();
        let region_picker = self.picker(
            ui,
            "region",
            region,
            regions
                .iter()
                .map(|r| format!("{} · {}", r.id, r.name(lang))),
            move |forms, i| {
                let _ = forms.coordinates.select_region(regions[i].id);
                forms.load_definition();
            },
        );
        let templates = session.templates();
        let selected = match session.selection() {
            CoordinateTemplateSelection::Custom => None,
            CoordinateTemplateSelection::Template(id) => {
                templates.iter().position(|item| item.id == *id)
            }
        };
        let status = match selected {
            Some(i) if session.definition() == templates[i].definition => t.original,
            Some(_) => t.modified,
            None if templates.is_empty() => t.no_templates,
            None => t.custom_status,
        };
        let template_picker = self.picker(
            ui,
            "template",
            selected.map_or(0, |i| i + 1),
            std::iter::once(t.custom.to_owned()).chain(
                templates
                    .iter()
                    .map(|item| coordinates::template_name(lang, item.name)),
            ),
            |forms, i| {
                if i == 0 {
                    forms.coordinates.select_custom();
                } else if let Some(template) = forms.coordinates.templates().get(i - 1) {
                    let _ = forms.coordinates.select_template(template.id.clone());
                }
                forms.load_definition();
            },
        );
        let mut body = col()
            .w_full()
            .gap(GAP_FORM)
            .child(
                row()
                    .gap(GAP_BLOCK)
                    .center_y()
                    .child(caption(ui, t.region).w(FORM_COL_W))
                    .child(region_picker.min_w(0.0).grow(1.0)),
            )
            .child(
                row()
                    .gap(GAP_BLOCK)
                    .center_y()
                    .child(caption(ui, t.template).w(FORM_COL_W))
                    .child(template_picker.min_w(0.0).grow(1.0)),
            )
            .child(self.editor(Field::Definition, t.definition, ui))
            .child(caption(ui, status))
            .child(
                row().gap(GAP_BLOCK).items_end().children(
                    [
                        (Coord::Latitude, t.latitude),
                        (Coord::Longitude, t.longitude),
                        (Coord::Height, t.height),
                    ]
                    .into_iter()
                    .map(|(field, label)| {
                        self.editor(Field::Coordinate(field), label, ui).grow(1.0)
                    }),
                ),
            )
            .child(
                row()
                    .gap(GAP_FORM)
                    .child(
                        ui.button("coord-info", t.info, false, |s| {
                            s.apply(Action::CoordinateInfo)
                        })
                        .grow(1.0),
                    )
                    .child(
                        ui.button("coord-reset", t.reset, false, |s| {
                            s.apply(Action::CoordinateReset)
                        })
                        .grow(1.0),
                    )
                    .child(calculate(ui, lang).grow(1.0)),
            );
        if let Some(result) = session.result() {
            let output = match result {
                Ok(point) => format!(
                    "{}: {:.3}\n{}: {:.3}",
                    t.northing, point.northing_m, t.easting, point.easting_m
                ),
                Err(error) => coordinates::error(lang, error),
            };
            body = body.child(answer(ui, "form-result", output));
        }
        body.child(caption(ui, t.accuracy))
            .child(caption(ui, t.session))
    }
}

fn caption(ui: Ui, label: &str) -> El {
    text(label)
        .font(type_::LABEL)
        .color(ui.colors.text_secondary)
        .wrap()
}

fn calculate(ui: Ui, lang: Lang) -> El {
    ui.button("calculate", lang.text().calculate, true, |s| {
        s.apply(Action::Calculate)
    })
}

fn answer(ui: Ui, key: &str, output: String) -> El {
    col()
        .padding(PAD_PANEL)
        .radius(RADIUS_PANEL)
        .fill(ui.accent.alpha(0.12))
        .child(
            text(output)
                .key(key)
                .wrap()
                .font(type_::TITLE)
                .color(ui.colors.text)
                .selectable(true),
        )
}

fn help_view(lang: Lang, ui: Ui) -> El {
    let t = coordinates::text(lang);
    let help = format!(
        "{}\n{}: {}\n{}: {}\n\n{}",
        t.help.replace("\r\n", "\n"),
        t.source,
        catalogue::SOURCE,
        t.revision,
        catalogue::REVISION,
        catalogue::LICENSE
    );
    col()
        .w_full()
        .gap(GAP_BLOCK)
        .child(ui.button("coord-back", t.back, true, |s| {
            s.apply(Action::CoordinateInfo)
        }))
        .child(
            text(help)
                .key("coord-help")
                .font(type_::BODY)
                .color(ui.colors.text)
                .wrap()
                .selectable(true),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{app, base_size};
    use rune::{Env, Key, Runtime};
    use rustic_calc_app::startup::LaunchOptions;

    fn start(mode: Mode) -> Runtime<State> {
        let options = LaunchOptions {
            mode,
            ..LaunchOptions::parse([])
        };
        let state = State::new(options, Date::new(2024, 2, 29).unwrap());
        let size = base_size(mode);
        let mut rt = app(state, size).headless_runtime(size, Env::new(false, 1.0));
        rt.frame(0.0);
        rt
    }

    fn key(rt: &mut Runtime<State>, key: Key) {
        rt.key(key.into());
        rt.frame(0.0);
    }

    #[test]
    fn native_edit_is_live_and_preserves_partial_input_across_modes() {
        let mut rt = start(Mode::UnitConversion);
        rt.click("field-Unit(Value)");
        key(&mut rt, Key::Text("12,".into()));
        assert_eq!(rt.state.forms.units.text(UnitField::Value), "12,");
        rt.update(|s, _| s.set_mode(Mode::DateCalculation));
        rt.frame(0.0);
        rt.click("field-Date(From)");
        key(&mut rt, Key::Enter);
        assert!(matches!(
            rt.state.forms.date.result(),
            Some(Ok(DateOutcome::Difference { total_days: 0, .. }))
        ));
        rt.update(|s, _| s.set_mode(Mode::UnitConversion));
        rt.frame(0.0);
        let forms = &rt.state.forms;
        let slot = forms.slot(Field::Unit(UnitField::Value));
        assert_eq!(forms.editors[slot].1.text, "12,");
    }

    #[test]
    fn dcs_percent_and_loop_helper_update_separately() {
        let mut rt = start(Mode::UnitConversion);
        rt.update(|s, _| {
            s.forms
                .units
                .select_category(rustic_calc_app::units::CategoryId::DcsSignals)
                .unwrap();
        });
        rt.click("unit-to");
        rt.click("unit-to-1");
        rt.click("field-Unit(Value)");
        key(&mut rt, Key::Text("50".into()));
        let units = &rt.state.forms.units;
        assert_eq!(units.conversion_result(), ConversionResult::Value(12.0));
        assert_eq!(units.dcs_loop_result().unwrap().unwrap().resistance, 2000.0);
        assert!(rt.find("unit-result").is_some());
        assert!(rt.find("form-result").is_some());
    }

    #[test]
    fn worksheet_solve_target_is_excluded_but_its_draft_survives() {
        let mut rt = start(Mode::Worksheet(WorksheetKind::Mortgage));
        let index = rt.state.forms.sheet_index(WorksheetKind::Mortgage);
        let field = Field::Sheet(index, WorksheetField::PurchasePrice);
        let id = format!("field-{field:?}");
        rt.click(&id);
        key(&mut rt, Key::Text("100000".into()));
        rt.click("solve-for");
        rt.click("solve-for-0");
        assert!(rt.find(&id).is_none());
        assert_eq!(
            rt.state.forms.sheets[index].text(WorksheetField::PurchasePrice),
            Some("100000")
        );
        rt.click("solve-for");
        rt.click("solve-for-3");
        assert!(rt.find(&id).is_some());
        assert_eq!(
            rt.state.forms.sheets[index].text(WorksheetField::PurchasePrice),
            Some("100000")
        );
    }

    #[test]
    fn coordinates_submit_help_and_template_drafts_use_the_same_session() {
        let mut rt = start(Mode::Coordinates);
        rt.click("field-Coordinate(Latitude)");
        key(&mut rt, Key::Text("55,7558".into()));
        rt.click("field-Coordinate(Longitude)");
        key(&mut rt, Key::Text("37.6173".into()));
        key(&mut rt, Key::Enter);
        assert!(matches!(rt.state.forms.coordinates.result(), Some(Ok(_))));
        key(&mut rt, Key::Function(2));
        assert!(rt.state.forms.help);
        key(&mut rt, Key::Escape);
        assert!(!rt.state.forms.help);
        rt.click("template");
        rt.click("template-0");
        rt.click("field-Definition");
        key(&mut rt, Key::Text("+proj=".into()));
        assert_eq!(rt.state.forms.coordinates.definition(), "+proj=");
        assert!(rt.state.forms.coordinates.result().is_none());
        rt.click("template");
        rt.click("template-1");
        assert_ne!(rt.state.forms.coordinates.definition(), "+proj=");
        rt.click("template");
        rt.click("template-0");
        assert_eq!(rt.state.forms.coordinates.definition(), "+proj=");
        rt.click("coord-reset");
        assert_eq!(rt.state.forms.coordinates.definition(), "");
    }
}
