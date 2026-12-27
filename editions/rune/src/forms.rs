//! Rune owns focus, selection and undo. Sessions own the raw drafts and results.
use super::classic::coordinate_text;
use super::{State, Ui, metrics::*};
use rune::{Align, El, HasPopup, Key, ScrollSpec, Side, TextEdit, col, row, text, text_input};
use rustic_calc_app::actions::Action;
use rustic_calc_app::coordinate_session::{
    CoordinateInputField as Coord, CoordinateSession, CoordinateTemplateSelection,
};
use rustic_calc_app::date::{
    DateError, DateField, DateMode, DateOperation, DateOutcome, DateSession,
};
use rustic_calc_app::engine::{Mode, WorksheetKind, format_number};
use rustic_calc_app::i18n::{self, Lang, coordinates};
use rustic_calc_app::unit_session::{ConversionResult, UnitField, UnitIndex, UnitSession};
use rustic_calc_app::units::{CategoryId, Date, format_date, format_resistance};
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
    last_editor: Option<usize>,
    grouping: bool,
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
            UnitField::ConvertedValue,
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
            last_editor: None,
            grouping: super::classic::DEFAULT_GROUPING,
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
            Field::Unit(id) => {
                self.units.set_text(id, value);
                if matches!(id, UnitField::Value | UnitField::ConvertedValue) {
                    self.sync_unit_editor();
                }
            }
            Field::Date(id) => self.date.set_text(id, value),
            Field::Sheet(i, id) => {
                self.sheets[i].set_text(id, value);
            }
            Field::Coordinate(id) => self.coordinates.set_text(id, value),
            Field::Definition => self.coordinates.set_definition(value),
        }
    }

    fn sync_unit_editor(&mut self) {
        let opposite = if self.units.input_field() == UnitField::Value {
            UnitField::ConvertedValue
        } else {
            UnitField::Value
        };
        let value = self.units.conversion_text(opposite, self.grouping);
        let slot = self.slot(Field::Unit(opposite));
        let editor = &mut self.editors[slot].1;
        // Replace only the derived editor; the source's native undo/caret/IME
        // remain intact. This is a state update, not an input event.
        if editor.text != value {
            editor.replace_text(&value);
        }
    }

    pub(super) fn set_grouping(&mut self, grouping: bool) {
        self.grouping = grouping;
        self.sync_unit_editor();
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
            (Mode::Coordinates, Action::CoordinateReset) if !self.help => {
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
            Mode::Coordinates => self.coordinate_view(lang, ui),
            _ => unreachable!("calculator modes have their own keypad"),
        }
        .key(format!("form-{mode:?}"))
        .overlay_target("form-options")
    }

    // The menu takes keyboard focus. Paste into the last active editor only
    // while it is still visible, otherwise use the form's first input.
    pub(super) fn paste(&mut self, mode: Mode, value: &str) -> bool {
        if value.is_empty() || self.help {
            return false;
        }
        let visible = |field: Field| match (mode, field) {
            (Mode::UnitConversion, Field::Unit(id)) => {
                matches!(id, UnitField::Value | UnitField::ConvertedValue)
                    || self.units.category_id() == CategoryId::DcsSignals
            }
            (Mode::DateCalculation, Field::Date(id)) => match id {
                DateField::From => true,
                DateField::To => self.date.mode() == DateMode::Difference,
                _ => self.date.mode() == DateMode::Shift,
            },
            (Mode::Worksheet(kind), Field::Sheet(i, id)) => {
                self.sheets[i].kind() == kind && self.sheets[i].target() != id
            }
            (Mode::Coordinates, Field::Coordinate(_) | Field::Definition) => true,
            _ => false,
        };
        let Some(slot) = self
            .last_editor
            .filter(|&slot| visible(self.editors[slot].0))
            .or_else(|| self.editors.iter().position(|&(field, _)| visible(field)))
        else {
            return false;
        };
        let (field, editor) = &mut self.editors[slot];
        editor.set_single_line(*field != Field::Definition);
        editor.paste(value);
        self.sync(slot);
        true
    }

    pub(super) fn result_text(&self, mode: Mode, lang: Lang, grouping: bool) -> String {
        match mode {
            Mode::UnitConversion => match self.units.conversion_result() {
                ConversionResult::Value(value) if value.is_finite() => {
                    format_number(value, grouping)
                }
                _ => String::new(),
            },
            Mode::DateCalculation => match self.date.result() {
                Some(Ok(DateOutcome::Difference { total_days, .. })) => {
                    format!("{total_days} {}", lang.text().days_suffix)
                }
                Some(Ok(DateOutcome::Shifted(date))) => format_date(date),
                _ => String::new(),
            },
            Mode::Worksheet(kind) => self.sheets[self.sheet_index(kind)]
                .formatted_result(grouping)
                .unwrap_or_default(),
            Mode::Coordinates => coordinate_text::copy(&self.coordinates, lang),
            _ => String::new(),
        }
    }

    fn editor(&self, field: Field, label: &str, ui: Ui) -> El {
        let slot = self.slot(field);
        let input = control(
            ui,
            text_input(&self.editors[slot].1, Ui::font(FONT_BODY).lh(FIELD_LABEL_H)),
        )
        .key(format!("field-{field:?}"))
        .label(label)
        .w_full()
        .min_w(0.0)
        .color(Ui::color(ui.palette.control_text))
        .on_focus_change(move |s: &mut State, focused, _| {
            if focused {
                s.forms.last_editor = Some(slot);
            }
        })
        .on_edit(move |s: &mut State| &mut s.forms.editors[slot].1)
        .on_input_change(move |s: &mut State, _| s.forms.sync(slot));
        if field == Field::Definition {
            col()
                .h(COORDINATE_EDITOR_H)
                .scroll(ScrollSpec::default())
                .child(input.wrap().min_h(COORDINATE_EDITOR_H))
        } else {
            input
                .single_line()
                .h(if field == Field::Unit(UnitField::ConvertedValue) {
                    RESULT_H
                } else {
                    FIELD_H
                })
                .on_submit(|s: &mut State, _| s.apply(Action::Calculate))
        }
    }

    // Rune's anchored modal keeps the form stationary and returns focus to
    // the trigger on selection, Escape or an outside click.
    fn picker(
        &self,
        ui: Ui,
        key: &'static str,
        selected: usize,
        items: impl Iterator<Item = impl AsRef<str>> + Clone,
        select: impl Fn(&mut Forms, usize) + Copy + 'static,
    ) -> El {
        let p = ui.palette;
        let label = items.clone().nth(selected).expect("current selection");
        let label = label.as_ref();
        let open = self.open == Some(key);
        let show = move |s: &mut State, tx: &mut rune::Tx| {
            s.forms.open = Some(key);
            tx.instant();
            tx.scroll_into_view(format!("{key}-{selected}"));
        };
        let trigger = row()
            .key(key)
            .role("combobox")
            .label(label)
            .has_popup(HasPopup::Listbox)
            .expanded(open)
            .focusable(true)
            .center_y()
            .h(FIELD_H)
            .px(PAD_PANEL)
            .fill(Ui::color(p.control_bg))
            .border(
                1.0,
                Ui::color(if open {
                    p.control_focus_border
                } else {
                    p.border
                }),
            )
            .hover_border(Ui::color(p.control_hover_border))
            .focus_ring(1.0, 0.0, Ui::color(p.control_focus_border))
            .press_on_return()
            .on_press(show)
            .on_key(move |s: &mut State, event, tx| {
                if matches!(event.key, Key::Down | Key::Up | Key::Function(4)) {
                    show(s, tx);
                    return true;
                }
                false
            })
            .child(
                text(label)
                    .font(Ui::font(FONT_BODY))
                    .color(Ui::color(p.control_text))
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
            )
            .child(
                text(if open { "⌃" } else { "⌄" })
                    .font(Ui::font(FONT_BODY))
                    .color(Ui::color(p.control_text)),
            );
        if !open {
            return trigger;
        }
        let id = format!("{key}-list");
        let list = col()
            .key(&id)
            .role("listbox")
            .label(label)
            .anchored_fit(key, Side::Bottom, Align::Start, 0.0)
            .w_full()
            .max_h((COMBO_LIST_H / COMBO_ITEM_H).floor() * COMBO_ITEM_H)
            .scroll(ScrollSpec::default())
            .fill(Ui::color(p.control_bg))
            .border(1.0, Ui::color(p.control_focus_border))
            .modal(true, |s: &mut State| s.forms.open = None)
            .focus_return(key)
            .focus_group()
            .children(items.enumerate().map(|(index, item)| {
                let active = index == selected;
                let choose = move |s: &mut State| {
                    s.forms.open = None;
                    if selected != index {
                        select(&mut s.forms, index);
                    }
                };
                let option = row()
                    .key(format!("{key}-{index}"))
                    .role("option")
                    .label(item.as_ref())
                    .h(COMBO_ITEM_H)
                    .px(PAD_PANEL)
                    .center_y()
                    .focusable(true)
                    .focus_selected(active)
                    .focus_ring(1.0, -1.0, Ui::color(p.control_focus_border))
                    .hover_fill(Ui::color(p.selection_bg))
                    .press_on_return()
                    .on_press(choose)
                    .child(
                        text(item.as_ref())
                            .font(Ui::font(FONT_BODY))
                            .color(Ui::color(if active {
                                p.selection_text
                            } else {
                                p.control_text
                            }))
                            .truncate(),
                    );
                if active {
                    option.autofocus().fill(Ui::color(p.selection_bg))
                } else {
                    option
                }
            }));
        // The overlay host spans the form. Only the split columns need a
        // narrower popup matching their trigger.
        let list = match key {
            "operation" => list.w(FORM_COL_W),
            "region" | "template" => list.w((ui.width - 2.0 * MARGIN - GAP_SECTION) / 2.0),
            _ => list,
        };
        trigger.controls(id).portal("form-options", list)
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
                forms.sync_unit_editor();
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
                forms.sync_unit_editor();
            },
        );
        let to = self.picker(ui, "unit-to", units.to_index().get(), names, |forms, i| {
            let _ = forms.units.select_to(UnitIndex::new(i));
            forms.sync_unit_editor();
        });

        let caption = |field, label: &str| {
            let error = if units.input_field() != field {
                match units.conversion_result() {
                    ConversionResult::InvalidInput => Some(t.error_invalid_input),
                    ConversionResult::Value(value) if !value.is_finite() => Some(t.error_overflow),
                    _ => None,
                }
            } else {
                None
            };
            match error {
                Some(error) => format!("{label} — {error}"),
                None => label.to_owned(),
            }
        };
        let from_caption = caption(UnitField::Value, t.from);
        let to_caption = caption(UnitField::ConvertedValue, t.to);
        let mut body = col()
            .w_full()
            .gap(GAP_SECTION)
            .child(form_title(ui, t.unit_title, category))
            .child(
                col()
                    .gap(GAP_BLOCK)
                    .child(
                        col()
                            .gap(GAP)
                            .child(labeled(
                                ui,
                                &from_caption,
                                self.editor(Field::Unit(UnitField::Value), t.from, ui),
                            ))
                            .child(from),
                    )
                    .child(
                        col()
                            .gap(GAP)
                            .child(labeled(
                                ui,
                                &to_caption,
                                self.editor(Field::Unit(UnitField::ConvertedValue), t.to, ui),
                            ))
                            .child(to),
                    ),
            );
        if let Some(result) = units.dcs_loop_result() {
            let number = |value| format_number(value, grouping);
            let (resistance, power, standard) = match result {
                Ok(v) => (
                    format!("R = {}", format_resistance(v.resistance, grouping)),
                    format!(
                        "P = {} W  ·  ≥ {} W",
                        number(v.power),
                        number(v.recommended_wattage)
                    ),
                    format!(
                        "E24: {} → {} mA",
                        format_resistance(v.standard_resistance, grouping),
                        number(v.actual_current_ma)
                    ),
                ),
                Err(_) => (
                    "R = —".into(),
                    "P = —".into(),
                    t.loop_positive_values.into(),
                ),
            };
            let inputs = row().gap(GAP_FORM).items_end().children(
                [
                    (UnitField::LoopVoltage, t.dcs_loop_voltage),
                    (UnitField::LoopCurrentMa, t.dcs_loop_current),
                ]
                .into_iter()
                .map(|(field, label)| {
                    labeled(ui, label, self.editor(Field::Unit(field), label, ui)).grow(1.0)
                }),
            );
            body = body.child(
                ui.panel()
                    .key("dcs-loop")
                    .gap(GAP_BLOCK)
                    .child(
                        col()
                            .gap(GAP)
                            .child(heading(ui, t.dcs_loop_title).h(FIELD_LABEL_H))
                            .child(inputs),
                    )
                    .child(
                        col()
                            .gap(GAP_HAIRLINE)
                            .child(heading(ui, &resistance).key("form-result").selectable(true))
                            .child(label(ui, &power).selectable(true))
                            .child(label(ui, &standard).selectable(true)),
                    ),
            );
        }
        body
    }

    fn date_view(&self, lang: Lang, ui: Ui) -> El {
        let t = lang.text();
        let shift = self.date.mode() == DateMode::Shift;
        let mode = self.picker(
            ui,
            "date-mode",
            usize::from(shift),
            [t.date_diff_mode, t.date_shift_mode].into_iter(),
            |forms, i| {
                forms
                    .date
                    .set_mode([DateMode::Difference, DateMode::Shift][i]);
            },
        );
        let field = |id, label| labeled(ui, label, self.editor(Field::Date(id), label, ui));
        let second = if shift {
            let operations = self.picker(
                ui,
                "operation",
                usize::from(self.date.operation() == DateOperation::Subtract),
                [t.add, t.subtract].into_iter(),
                |forms, i| {
                    forms
                        .date
                        .set_operation([DateOperation::Add, DateOperation::Subtract][i]);
                },
            );
            labeled(ui, t.operation, operations)
        } else {
            field(DateField::To, t.to)
        };
        let mut inputs = col().gap(DATE_GAP_ROW).child(
            row()
                .gap(FORM_COL_GAP)
                .child(field(DateField::From, t.from).w(FORM_COL_W))
                .child(second.w(FORM_COL_W)),
        );
        if shift {
            inputs = inputs.child(
                row()
                    .key("date-offsets")
                    .gap(DATE_FIELD_STEP - DATE_FIELD_W)
                    .children(
                        [
                            (DateField::Years, t.years),
                            (DateField::Months, t.months),
                            (DateField::Days, t.days),
                        ]
                        .into_iter()
                        .map(|(id, name)| field(id, name).w(DATE_FIELD_W)),
                    ),
            );
        }
        let mut actions = row().gap(GAP_FORM).items_start().child(calculate(ui, lang));
        if let Some(Err(error)) = self.date.result() {
            let message = match error {
                DateError::InvalidDate(_) => t.invalid_date.into(),
                DateError::InvalidOffset(field) => {
                    let name = match field {
                        DateField::Years => t.years,
                        DateField::Months => t.months,
                        DateField::Days => t.days,
                        DateField::From => t.from,
                        DateField::To => t.to,
                    };
                    format!("{name}: {}", t.field_nonnegative_integer)
                }
                DateError::OutOfBounds => t.date_out_of_bound.into(),
            };
            actions = actions.child(error_label(ui, &message).min_h(DATE_ERROR_H).grow(1.0));
        }

        let mut results = col().gap(GAP_FORM);
        if !shift {
            let parts = match self.date.result() {
                Some(Ok(DateOutcome::Difference {
                    years,
                    months,
                    weeks,
                    days,
                    ..
                })) => i18n::date_parts(lang, years, months, weeks, days),
                _ => String::new(),
            };
            results = results.child(
                labeled(ui, t.diff_ymwd, answer(ui, "date-parts", parts, false, 0.0))
                    .key("date-difference"),
            );
        }
        let output = self.result_text(Mode::DateCalculation, lang, false);
        results = results.child(labeled(
            ui,
            if shift { t.result_date } else { t.diff_days },
            answer(ui, "form-result", output, false, 0.0),
        ));
        col()
            .w_full()
            .gap(GAP_SECTION)
            .child(form_title(ui, t.date_title, mode))
            .child(inputs.child(actions))
            .child(results)
    }

    fn sheet_view(&self, index: usize, lang: Lang, ui: Ui, grouping: bool) -> El {
        let sheet = &self.sheets[index];
        let targets = sheet.target_options();
        let target = targets.iter().position(|&id| id == sheet.target()).unwrap();
        let picker = self.picker(
            ui,
            "solve-for",
            target,
            targets.iter().map(|field| field.label(lang)),
            move |forms, i| {
                forms.sheets[index].set_target(targets[i]);
            },
        );
        let inputs = sheet
            .fields()
            .iter()
            .copied()
            .filter(|&id| id != sheet.target())
            .map(|field| {
                let name = field.label(lang);
                row()
                    .key(format!("sheet-row-{field:?}"))
                    .gap(SHEET_FIELD_OFFSET - SHEET_LABEL_W)
                    .center_y()
                    .child(label(ui, name).w(SHEET_LABEL_W))
                    .child(self.editor(Field::Sheet(index, field), name, ui).grow(1.0))
            });
        let result = sheet.formatted_result(grouping).unwrap_or_default();
        let actions = row()
            .gap(SHEET_RESULT_OFFSET - FORM_ACTION_W)
            .items_end()
            .child(calculate(ui, lang))
            .child(
                labeled(
                    ui,
                    sheet.target().label(lang),
                    answer(ui, "form-result", result, false, SHEET_RESULT_OFFSET),
                )
                .grow(1.0),
            );
        let mut fields = col().gap(SHEET_ROW_GAP).children(inputs).child(actions);
        if let Some(message) = sheet.display_error(lang) {
            fields = fields.child(error_label(ui, &message).min_h(SHEET_ERROR_H));
        }
        col()
            .w_full()
            .gap(GAP_SECTION + GAP_BLOCK)
            .child(form_title(ui, lang.text().worksheet_title, picker))
            .child(fields)
    }

    fn coordinate_view(&self, lang: Lang, ui: Ui) -> El {
        let t = coordinates::text(lang);
        let session = &self.coordinates;
        let (key, toggle) = if self.help {
            ("coord-back", t.back)
        } else {
            ("coord-info", t.info)
        };
        let body = col().w_full().gap(GAP_SECTION).child(
            row()
                .gap(GAP_FORM)
                .center_y()
                .child(heading(ui, t.title).grow(1.0))
                .child(
                    ui.button(key, toggle, false, |s| s.apply(Action::CoordinateInfo))
                        .w(COORDINATE_TOOL_W)
                        .h(FORM_TITLE_H),
                ),
        );
        if self.help {
            let help = coordinate_text::help(lang);
            return body.h_full().child(
                control(ui, col())
                    .key("coord-help-view")
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(ScrollSpec::default())
                    .child(
                        text(help)
                            .key("coord-help")
                            .font(Ui::font(FONT_BODY))
                            .color(Ui::color(ui.palette.control_text))
                            .wrap()
                            .selectable(true),
                    ),
            );
        }
        let regions = CoordinateSession::regions();
        let region = regions
            .iter()
            .position(|item| item.id == session.region().as_str())
            .unwrap();
        let region_picker = self.picker(
            ui,
            "region",
            region,
            regions.iter().map(|r| r.name(lang)),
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

        let source = coordinate_text::source(session, &templates, lang);
        let choices = row()
            .gap(GAP_SECTION)
            .child(labeled(ui, t.region, region_picker).grow(1.0))
            .child(labeled(ui, t.template, template_picker).grow(1.0));
        let definition = col()
            .gap(GAP_HAIRLINE)
            .child(
                row()
                    .gap(GAP_FORM)
                    .center_y()
                    .child(label(ui, t.definition).grow(1.0))
                    .child(
                        ui.button("coord-reset", t.reset, false, |s| {
                            s.apply(Action::CoordinateReset)
                        })
                        .w(COORDINATE_TOOL_W)
                        .h(FIELD_H),
                    ),
            )
            .child(self.editor(Field::Definition, t.definition, ui))
            .child(caption(ui, &source));
        let inputs = row().gap(GAP_SECTION).items_end().children(
            [
                (Coord::Latitude, t.latitude),
                (Coord::Longitude, t.longitude),
                (Coord::Height, t.height),
            ]
            .into_iter()
            .map(|(id, name)| {
                labeled(ui, name, self.editor(Field::Coordinate(id), name, ui)).grow(1.0)
            }),
        );
        let (northing, easting, error) = match session.result() {
            Some(Ok(point)) => (
                coordinate_text::value(point.northing_m),
                coordinate_text::value(point.easting_m),
                String::new(),
            ),
            Some(Err(error)) => (
                String::new(),
                String::new(),
                coordinates::error(lang, error),
            ),
            None => Default::default(),
        };
        let results = row().gap(GAP_SECTION).items_end().children(
            [
                ("northing", t.northing, northing),
                ("easting", t.easting, easting),
            ]
            .into_iter()
            .map(|(key, name, value)| {
                let output = control(ui, row()).h(FIELD_H).center_y().child(
                    text(value)
                        .key(key)
                        .font(Ui::font(FONT_BODY))
                        .color(Ui::color(ui.palette.control_text))
                        .selectable(true),
                );
                labeled(ui, name, output).grow(1.0)
            }),
        );
        body.child(choices.key("coord-choices"))
            .child(definition.key("coord-definition"))
            .child(inputs.key("coord-inputs"))
            .child(
                col()
                    .key("coord-actions")
                    .gap(GAP_TIGHT)
                    .child(calculate(ui, lang))
                    .child(error_label(ui, &error)),
            )
            .child(results.key("coord-results"))
            .child(
                col()
                    .key("coord-notes")
                    .gap(GAP_HAIRLINE)
                    .child(caption(ui, t.accuracy))
                    .child(caption(ui, t.session)),
            )
    }
}

fn control(ui: Ui, input: El) -> El {
    let p = ui.palette;
    input
        .px(GAP_TIGHT)
        .py((FIELD_H - FIELD_LABEL_H) / 2.0)
        .fill(Ui::color(p.control_bg))
        .border(1.0, Ui::color(p.border))
        .hover_border(Ui::color(p.control_hover_border))
        .focus_ring(1.0, 0.0, Ui::color(p.control_focus_border))
        .focus_ring_always()
}

fn heading(ui: Ui, value: &str) -> El {
    text(value)
        .font(Ui::font(FONT_TITLE).lh(FORM_TITLE_H))
        .color(Ui::color(ui.palette.text))
        .truncate()
}

fn label(ui: Ui, value: &str) -> El {
    text(value)
        .font(Ui::font(FONT_BODY).lh(FIELD_LABEL_H))
        .color(Ui::color(ui.palette.muted))
        .min_h(FIELD_LABEL_H)
        .wrap()
}

fn caption(ui: Ui, value: &str) -> El {
    text(value)
        .font(Ui::font(FONT_SMALL).lh(FIELD_LABEL_H))
        .color(Ui::color(ui.palette.muted))
        .min_h(FIELD_LABEL_H)
        .wrap()
}

fn error_label(ui: Ui, value: &str) -> El {
    label(ui, value).color(Ui::color(ui.palette.error))
}

fn form_title(ui: Ui, title: &str, picker: El) -> El {
    col().gap(GAP).child(heading(ui, title)).child(picker)
}

fn labeled(ui: Ui, name: &str, field: El) -> El {
    col()
        .gap(GAP_HAIRLINE)
        .min_w(0.0)
        .child(label(ui, name))
        .child(field)
}

fn calculate(ui: Ui, lang: Lang) -> El {
    ui.button("calculate", lang.text().calculate, true, |s| {
        s.apply(Action::Calculate)
    })
    .w(FORM_ACTION_W)
    .h(FORM_ACTION_H)
}

fn answer(ui: Ui, key: &str, output: String, invalid: bool, offset: f32) -> El {
    let p = ui.palette;
    let available = ui.width - 2.0 * MARGIN - COLUMN_GAP - SIDEBAR_W - offset - 2.0 * PAD_RESULT;
    let size = if Ui::measure(&output, FONT_DISPLAY_MID) > available {
        FONT_DISPLAY_SMALL
    } else {
        FONT_DISPLAY_MID
    };
    row()
        .h(RESULT_H)
        .px(PAD_RESULT)
        .center_y()
        .justify_end()
        .radius(RADIUS_CONTROL)
        .fill(Ui::color(p.display_bg))
        .border(1.0, Ui::color(p.border))
        .child(
            text(output)
                .key(key)
                .font(Ui::font(size))
                .color(Ui::color(if invalid { p.error } else { p.text }))
                .selectable(true),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{app, classic};
    use rune::{Env, Key, Runtime};
    use rustic_calc_app::startup::LaunchOptions;

    fn start(mode: Mode) -> Runtime<State> {
        let options = LaunchOptions {
            mode,
            ..LaunchOptions::parse([])
        };
        let state = State::new(options, Date::new(2024, 2, 29).unwrap());
        let size = classic::client_size(mode, 1.0);
        let mut rt = app(state, size).headless_runtime(size, Env::new(false, 1.0));
        rt.frame(0.0);
        rt
    }

    fn key(rt: &mut Runtime<State>, key: Key) {
        rt.key(key.into());
        rt.frame(0.0);
    }

    #[test]
    fn coordinate_combos_match_their_columns_across_monitor_changes() {
        let mut rt = start(Mode::Coordinates);
        for scale in [1.0, 1.5, 2.0] {
            rt.set_viewport(crate::window_size(Mode::Coordinates, scale), scale);
            for _ in 0..3 {
                rt.frame(1.0 / 60.0);
            }
            rt.click("template");
            let trigger = rt.presented("template").unwrap().0;
            let list = rt.presented("template-list").unwrap().0;
            assert!(
                (list[0] - trigger[0]).abs() <= 1.0,
                "x {scale} {trigger:?} {list:?}"
            );
            assert!(
                (list[2] - trigger[2]).abs() <= 1.0,
                "width {scale} {trigger:?} {list:?}"
            );
            key(&mut rt, Key::Escape);
            assert!(rt.find("template-list").is_none());
        }
    }

    #[test]
    fn date_combo_keeps_fields_in_place_and_switches_to_shift() {
        let mut rt = start(Mode::DateCalculation);
        let from = rt.presented("field-Date(From)").unwrap().0;
        let to = rt.presented("field-Date(To)").unwrap().0;
        assert_eq!(to[1], from[1]);
        assert_eq!(to[0] - from[0], FORM_COL_W + FORM_COL_GAP);
        assert_eq!(from[2..], [FORM_COL_W, FIELD_H]);
        rt.click("date-mode");
        assert_eq!(rt.presented("field-Date(From)").unwrap().0, from);
        let list = rt.presented("date-mode-list").unwrap().0;
        let trigger = rt.presented("date-mode").unwrap().0;
        assert!((list[2] - trigger[2]).abs() <= 1.0);
        key(&mut rt, Key::Down);
        key(&mut rt, Key::Enter);
        assert_eq!(rt.state.forms.date.mode(), DateMode::Shift);
        assert_eq!(rt.presented("operation").unwrap().0, to);
        assert!(rt.find("field-Date(To)").is_none());
        rt.click("operation");
        rt.click("operation-1");
        rt.click("calculate");
        assert_eq!(
            rt.state
                .forms
                .result_text(Mode::DateCalculation, Lang::En, false),
            "29.02.2024"
        );
    }

    #[test]
    fn paste_respects_last_selection_and_skips_hidden_fields() {
        let mut rt = start(Mode::DateCalculation);
        rt.click("field-Date(To)");
        rt.update(|s, _| {
            let forms = &mut s.forms;
            let slot = forms.slot(Field::Date(DateField::To));
            forms.editors[slot].1.set_selection(0, 10);
            assert!(forms.paste(Mode::DateCalculation, "01.03.2024"));
            forms.date.calculate();
            assert!(matches!(
                forms.date.result(),
                Some(Ok(DateOutcome::Difference { total_days: 1, .. }))
            ));
            assert!(forms.paste(Mode::UnitConversion, "25,5"));
            assert_eq!(forms.units.text(UnitField::Value), "25,5");
            assert_eq!(forms.date.text(DateField::To), "01.03.2024");
            assert_eq!(
                forms.result_text(Mode::UnitConversion, Lang::En, false),
                format_number(25.5, false)
            );
        });
    }

    #[test]
    fn native_edit_is_live_and_preserves_partial_input_across_modes() {
        let mut rt = start(Mode::UnitConversion);
        rt.click("field-Unit(Value)");
        key(&mut rt, Key::Text("12,".into()));
        assert_eq!(rt.state.forms.units.text(UnitField::Value), "12,");
        rt.update(|s, tx| s.set_mode(Mode::DateCalculation, tx));
        rt.frame(0.0);
        rt.click("field-Date(From)");
        key(&mut rt, Key::Enter);
        assert!(matches!(
            rt.state.forms.date.result(),
            Some(Ok(DateOutcome::Difference { total_days: 0, .. }))
        ));
        rt.update(|s, tx| s.set_mode(Mode::UnitConversion, tx));
        rt.frame(0.0);
        let forms = &rt.state.forms;
        let slot = forms.slot(Field::Unit(UnitField::Value));
        assert_eq!(forms.editors[slot].1.text, "12,");
    }

    #[test]
    fn editing_either_unit_input_updates_the_opposite_editor() {
        let mut rt = start(Mode::UnitConversion);
        rt.update(|s, _| {
            let forms = &mut s.forms;
            forms
                .units
                .select_category(CategoryId::Temperature)
                .unwrap();
            forms.units.select_from(UnitIndex::new(1)).unwrap();
            forms.units.select_to(UnitIndex::new(0)).unwrap();
            forms.sync_unit_editor();
        });
        rt.frame(0.0);
        rt.click("field-Unit(Value)");
        key(&mut rt, Key::Text("32".into()));
        let to = rt.state.forms.slot(Field::Unit(UnitField::ConvertedValue));
        let from = rt.state.forms.slot(Field::Unit(UnitField::Value));
        assert_eq!(rt.state.forms.editors[to].1.text, "0");
        rt.click("field-Unit(ConvertedValue)");
        rt.update(|s, _| s.forms.editors[to].1.set_selection(0, 1));
        key(&mut rt, Key::Text("100,0".into()));
        assert_eq!(
            rt.state.forms.units.input_field(),
            UnitField::ConvertedValue
        );
        assert_eq!(rt.state.forms.editors[to].1.text, "100,0");
        assert_eq!(rt.state.forms.editors[from].1.text, "212");
        rt.update(|s, _| s.forms.editors[to].1.set_selection(0, 5));
        key(&mut rt, Key::Text("-".into()));
        assert_eq!(rt.state.forms.editors[to].1.text, "-");
        assert_eq!(rt.state.forms.editors[from].1.text, "");
    }

    #[test]
    fn dcs_percent_and_loop_helper_update_separately() {
        let mut rt = start(Mode::UnitConversion);
        rt.click("category");
        let dcs = rt
            .state
            .forms
            .units
            .categories()
            .iter()
            .position(|c| c.id == CategoryId::DcsSignals)
            .unwrap();
        key(&mut rt, Key::Home);
        for _ in 0..dcs {
            key(&mut rt, Key::Down);
        }
        key(&mut rt, Key::Enter);
        assert_eq!(rt.state.forms.units.category_id(), CategoryId::DcsSignals);
        rt.click("unit-to");
        rt.click("unit-to-1");
        rt.click("field-Unit(Value)");
        key(&mut rt, Key::Text("50".into()));
        let units = &rt.state.forms.units;
        assert_eq!(units.conversion_result(), ConversionResult::Value(12.0));
        assert_eq!(units.dcs_loop_result().unwrap().unwrap().resistance, 2000.0);
        assert!(rt.find("field-Unit(ConvertedValue)").is_some());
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
        rt.click("region");
        let list = rt.presented("region-list").unwrap().0;
        let region = CoordinateSession::regions()
            .iter()
            .position(|item| item.id == rt.state.forms.coordinates.region().as_str())
            .unwrap();
        let selected = rt.presented(&format!("region-{region}")).unwrap().0;
        assert!(selected[1] >= list[1] && selected[1] + selected[3] <= list[1] + list[3]);
        key(&mut rt, Key::Escape);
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
