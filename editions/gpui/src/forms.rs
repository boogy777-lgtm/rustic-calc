//! GPUI rendering of the Win32 forms. The parent supplies the outside margins,
//! menu and statistics sidebar. Controls here use the remaining client area.
use super::*;
use classic::coordinate_text;
use gpui::{Div, FontWeight, ScrollHandle, SharedString, deferred};
use metrics::*;
use rustic_calc_app::i18n::{self, coordinates as strings};
use rustic_calc_app::units::{format_date, format_resistance};

type Skin = &'static Palette;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Picker {
    DateMode,
    Operation,
    Category,
    From,
    To,
    Target,
    Region,
    Template,
}

struct OpenList {
    picker: Picker,
    cursor: usize,
    count: usize,
    scroll: ScrollHandle,
}

#[derive(Default)]
pub(super) struct FormUi {
    list: Option<OpenList>,
}

fn next_row(key: &str, current: usize, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let page = (COMBO_LIST_H / COMBO_ITEM_H) as usize;
    Some(match key {
        "up" => current.saturating_sub(1),
        "down" => (current + 1).min(last),
        "pageup" => current.saturating_sub(page),
        "pagedown" => (current + page).min(last),
        "home" => 0,
        "end" => last,
        _ => return None,
    })
}

impl GpuiCalc {
    pub(super) fn handle_form_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let Some(list) = &mut self.form_ui.list else {
            return false;
        };
        if let Some(row) = next_row(key, list.cursor, list.count) {
            list.cursor = row;
            list.scroll.scroll_to_item(row);
        } else if key == "enter" {
            let (picker, index) = (list.picker, list.cursor);
            self.choose(picker, index);
        } else if matches!(key, "escape" | "tab") {
            self.form_ui.list = None;
            if key == "tab" {
                cx.notify();
                return false;
            }
        } else {
            return false;
        }
        true
    }

    fn choose(&mut self, picker: Picker, index: usize) {
        self.form_ui.list = None;
        match picker {
            Picker::DateMode => self.date.set_mode(if index == 0 {
                DateMode::Difference
            } else {
                DateMode::Shift
            }),
            Picker::Operation => self.date.set_operation(if index == 0 {
                DateOperation::Add
            } else {
                DateOperation::Subtract
            }),
            Picker::Category => {
                if index != self.units.category_index()
                    && let Some(category) = self.units.categories().get(index)
                {
                    let _ = self.units.select_category(category.id);
                }
            }
            Picker::From => {
                let _ = self.units.select_from(UnitIndex::new(index));
            }
            Picker::To => {
                let _ = self.units.select_to(UnitIndex::new(index));
            }
            Picker::Target => {
                if let Some(sheet) = self.active_worksheet_mut()
                    && let Some(&field) = sheet.target_options().get(index)
                {
                    sheet.set_target(field);
                }
            }
            Picker::Region => {
                if let Some(region) = CoordinateSession::regions().get(index) {
                    let _ = self.coordinates.select_region(region.id);
                }
            }
            Picker::Template => {
                if index == 0 {
                    self.coordinates.select_custom();
                } else if let Some(template) = self.coordinates.templates().get(index - 1) {
                    let _ = self.coordinates.select_template(template.id.clone());
                }
            }
        }
        if matches!(picker, Picker::Region | Picker::Template) {
            self.selections[input_index(InputTarget::CoordinateDefinition)] = Selection::default();
        }
        self.clear_hidden_focus();
    }

    // Only materialize the full list while it is visible. The closed region
    // selector needs one label even though its catalogue has dozens of rows.
    fn combo(
        &self,
        picker: Picker,
        selected: usize,
        count: usize,
        label: impl Fn(usize) -> SharedString,
        p: Skin,
        cx: &mut Context<Self>,
    ) -> Div {
        let list = self.form_ui.list.as_ref().filter(|l| l.picker == picker);
        let open = list.is_some();
        let field = div()
            .size_full()
            .flex()
            .items_center()
            .pl(dp(PAD_PANEL - 1.))
            .border_1()
            .border_color(tint(if open {
                p.control_focus_border
            } else {
                p.border
            }))
            .when(!open, |d| {
                d.hover(|s| s.border_color(tint(p.control_hover_border)))
            })
            .bg(tint(p.control_bg))
            .text_color(tint(p.control_text))
            .child(
                div()
                    .min_w(px(0.))
                    .flex_1()
                    .truncate()
                    .child(label(selected)),
            )
            .child(combo_arrow(open, p))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.form_ui.list = if open {
                        None
                    } else {
                        if let Some(target) = this.focused_input.take() {
                            this.marked_ranges[input_index(target)] = None;
                        }
                        this.selecting_input = None;
                        let scroll = ScrollHandle::new();
                        scroll.scroll_to_item(selected);
                        Some(OpenList {
                            picker,
                            cursor: selected,
                            count,
                            scroll,
                        })
                    };
                    cx.notify();
                }),
            );
        let control = div()
            .relative()
            .w_full()
            .h(dp(FIELD_H))
            .flex_shrink_0()
            .child(field);
        let Some(list) = list else { return control };
        let popup = div()
            .id(("form-list", picker as usize))
            .absolute()
            .left_0()
            .top(dp(FIELD_H))
            .w_full()
            .h(dp((COMBO_ITEM_H * count as f32 + 2.0).min(COMBO_LIST_H)))
            .occlude()
            .overflow_y_scroll()
            .track_scroll(&list.scroll)
            .bg(tint(p.control_bg))
            .border_1()
            .border_color(tint(p.control_focus_border))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.form_ui.list = None;
                cx.notify();
            }))
            .children((0..count).map(|row| {
                let selected = row == list.cursor;
                div()
                    .h(dp(COMBO_ITEM_H))
                    .line_height(dp(COMBO_ITEM_H))
                    .px(dp(PAD_PANEL))
                    .truncate()
                    .bg(tint(if selected {
                        p.selection_bg
                    } else {
                        p.control_bg
                    }))
                    .text_color(tint(if selected {
                        p.selection_text
                    } else {
                        p.control_text
                    }))
                    .hover(|s| {
                        s.bg(tint(p.selection_bg))
                            .text_color(tint(p.selection_text))
                    })
                    .child(label(row))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.choose(picker, row);
                            cx.notify();
                            cx.stop_propagation();
                        }),
                    )
            }));
        control.child(deferred(popup))
    }

    fn calculate_button(&self, p: Skin, cx: &mut Context<Self>) -> impl IntoElement {
        form_button("calculate", self.lang.text().calculate, true, p)
            .w(dp(FORM_ACTION_W))
            .h(dp(FORM_ACTION_H))
            .flex_shrink_0()
            .on_click(cx.listener(|this, _, _, cx| {
                this.apply(Action::Calculate);
                cx.notify();
            }))
    }

    pub(super) fn date_result_text(&self) -> String {
        match self.date.result() {
            Some(Ok(DateOutcome::Difference { total_days, .. })) => {
                format!("{total_days} {}", self.lang.text().days_suffix)
            }
            Some(Ok(DateOutcome::Shifted(date))) => format_date(date),
            _ => String::new(),
        }
    }

    pub(super) fn render_date(
        &self,
        p: Skin,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let t = self.lang.text();
        let difference = self.date.mode() == DateMode::Difference;
        let mode = self.combo(
            Picker::DateMode,
            usize::from(!difference),
            2,
            |i| [t.date_diff_mode, t.date_shift_mode][i].into(),
            p,
            cx,
        );
        let mut content = form(t.date_title, mode, p);
        let second = if difference {
            self.render_input(InputTarget::Date(DateField::To), t.to, p, cx)
        } else {
            labeled(
                t.operation,
                self.combo(
                    Picker::Operation,
                    usize::from(self.date.operation() == DateOperation::Subtract),
                    2,
                    |i| [t.add, t.subtract][i].into(),
                    p,
                    cx,
                ),
                p,
            )
            .into_any()
        };
        content = content.child(
            div()
                .flex()
                .gap(dp(FORM_COL_GAP))
                .mb(dp(DATE_GAP_ROW))
                .child(div().w(dp(FORM_COL_W)).child(self.render_input(
                    InputTarget::Date(DateField::From),
                    t.from,
                    p,
                    cx,
                )))
                .child(div().w(dp(FORM_COL_W)).child(second)),
        );
        if !difference {
            let fields = [
                (DateField::Years, t.years),
                (DateField::Months, t.months),
                (DateField::Days, t.days),
            ];
            content = content.child(
                div()
                    .flex()
                    .gap(dp(DATE_FIELD_STEP - DATE_FIELD_W))
                    .mb(dp(DATE_GAP_ROW))
                    .children(fields.map(|(field, name)| {
                        div().w(dp(DATE_FIELD_W)).child(self.render_input(
                            InputTarget::Date(field),
                            name,
                            p,
                            cx,
                        ))
                    })),
            );
        }

        let error = match self.date.result() {
            Some(Err(DateError::InvalidDate(_))) => t.invalid_date.to_owned(),
            Some(Err(DateError::InvalidOffset(field))) => {
                let label = match field {
                    DateField::Years => t.years,
                    DateField::Months => t.months,
                    DateField::Days => t.days,
                    DateField::From => t.from,
                    DateField::To => t.to,
                };
                format!("{label}: {}", t.field_nonnegative_integer)
            }
            Some(Err(DateError::OutOfBounds)) => t.date_out_of_bound.to_owned(),
            _ => String::new(),
        };
        content = content.child(
            div()
                .flex()
                .gap(dp(GAP_FORM))
                .mb(dp(GAP_SECTION))
                .child(self.calculate_button(p, cx))
                .child(line(error, DATE_ERROR_H, p.error).min_w(px(0.)).flex_1()),
        );
        if difference {
            let parts = match self.date.result() {
                Some(Ok(DateOutcome::Difference {
                    years,
                    months,
                    weeks,
                    days,
                    ..
                })) => i18n::date_parts(self.lang, years, months, weeks, days),
                _ => String::new(),
            };
            content = content.child(
                labeled(
                    t.diff_ymwd,
                    result_box(parts, false, 0., RESULT_SMALL_H, p, window, self.slide),
                    p,
                )
                .mb(dp(GAP_FORM)),
            );
        }
        content
            .child(labeled(
                if difference {
                    t.diff_days
                } else {
                    t.result_date
                },
                result_box(
                    self.date_result_text(),
                    false,
                    0.,
                    RESULT_SMALL_H,
                    p,
                    window,
                    self.slide,
                ),
                p,
            ))
            .into_any()
    }

    pub(super) fn render_unit(
        &self,
        p: Skin,
        _window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let t = self.lang.text();
        let categories = self.units.categories();
        let category = self.combo(
            Picker::Category,
            self.units.category_index(),
            categories.len(),
            |i| i18n::category(self.lang, categories[i].name).into(),
            p,
            cx,
        );
        let units = &self.units.category().units;
        let name = |i: usize| i18n::unit(self.lang, units[i].name).into();
        let caption = |field, label| {
            let error = if self.units.input_field() != field {
                match self.units.conversion_result() {
                    ConversionResult::InvalidInput => Some(t.error_invalid_input),
                    ConversionResult::Value(value) if !value.is_finite() => Some(t.error_overflow),
                    _ => None,
                }
            } else {
                None
            };
            match error {
                Some(error) => format!("{label} — {error}"),
                None => String::from(label),
            }
        };
        let mut content = form(t.unit_title, category, p)
            .child(self.render_input(
                InputTarget::Unit(UnitField::Value),
                caption(UnitField::Value, t.from),
                p,
                cx,
            ))
            .child(
                self.combo(
                    Picker::From,
                    self.units.from_index().get(),
                    units.len(),
                    name,
                    p,
                    cx,
                )
                .mt(dp(GAP)),
            )
            .child(
                self.render_input(
                    InputTarget::Unit(UnitField::ConvertedValue),
                    caption(UnitField::ConvertedValue, t.to),
                    p,
                    cx,
                )
                .mt(dp(GAP_BLOCK)),
            )
            .child(
                self.combo(
                    Picker::To,
                    self.units.to_index().get(),
                    units.len(),
                    name,
                    p,
                    cx,
                )
                .mt(dp(GAP)),
            );
        if let Some(result) = self.units.dcs_loop_result() {
            let (resistance, power, standard) = match result {
                Ok(value) => (
                    format!("R = {}", format_resistance(value.resistance, self.grouping)),
                    format!(
                        "P = {} W  ·  ≥ {} W",
                        format_number(value.power, self.grouping),
                        format_number(value.recommended_wattage, self.grouping)
                    ),
                    format!(
                        "E24: {} → {} mA",
                        format_resistance(value.standard_resistance, self.grouping),
                        format_number(value.actual_current_ma, self.grouping)
                    ),
                ),
                Err(_) => (
                    "R = —".into(),
                    "P = —".into(),
                    t.loop_positive_values.into(),
                ),
            };
            let inputs = div()
                .grid()
                .grid_cols(2)
                .gap(dp(GAP_FORM))
                .mt(dp(GAP))
                .child(self.render_input(
                    InputTarget::Unit(UnitField::LoopVoltage),
                    t.dcs_loop_voltage,
                    p,
                    cx,
                ))
                .child(self.render_input(
                    InputTarget::Unit(UnitField::LoopCurrentMa),
                    t.dcs_loop_current,
                    p,
                    cx,
                ));
            content = content.child(
                div()
                    .flex()
                    .flex_col()
                    .mt(dp(GAP_SECTION))
                    .bg(tint(p.panel))
                    .border_1()
                    .border_color(tint(p.panel_border))
                    .rounded(dp(RADIUS_PANEL))
                    .p(dp(PAD_PANEL - 1.))
                    .child(heading(t.dcs_loop_title, FIELD_LABEL_H, p))
                    .child(inputs)
                    .child(heading(resistance, SELECTOR_ITEM_H, p).mt(dp(GAP_BLOCK)))
                    .child(line(power, FIELD_LABEL_H, p.muted).mt(dp(GAP_HAIRLINE)))
                    .child(line(standard, FIELD_LABEL_H, p.muted).mt(dp(GAP_HAIRLINE))),
            );
        }
        content.into_any()
    }

    pub(super) fn render_worksheet(
        &self,
        p: Skin,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let sheet = self
            .active_worksheet()
            .expect("worksheet mode has a session");
        let choices = sheet.target_options();
        let target = sheet.target();
        let selected = choices
            .iter()
            .position(|&field| field == target)
            .unwrap_or(0);
        let combo = self.combo(
            Picker::Target,
            selected,
            choices.len(),
            |i| choices[i].label(self.lang).into(),
            p,
            cx,
        );
        let rows = sheet
            .fields()
            .iter()
            .copied()
            .filter(|&field| field != target)
            .map(|field| {
                div()
                    .flex()
                    .h(dp(FIELD_H))
                    .mb(dp(SHEET_ROW_GAP))
                    .gap(dp(SHEET_FIELD_OFFSET - SHEET_LABEL_W))
                    .child(line(field.label(self.lang), FIELD_H, p.muted).w(dp(SHEET_LABEL_W)))
                    .child(div().flex_1().min_w_0().child(self.render_input(
                        InputTarget::Worksheet(field),
                        "",
                        p,
                        cx,
                    )))
            });
        let result = result_box(
            sheet.formatted_result(self.grouping).unwrap_or_default(),
            false,
            SHEET_RESULT_OFFSET,
            RESULT_H,
            p,
            window,
            self.slide,
        );
        form(self.lang.text().worksheet_title, combo, p)
            .child(div().flex().flex_col().mt(dp(GAP_BLOCK)).children(rows))
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(dp(SHEET_RESULT_OFFSET - FORM_ACTION_W))
                    .child(self.calculate_button(p, cx))
                    .child(
                        labeled(target.label(self.lang), result, p)
                            .flex_1()
                            .min_w_0(),
                    ),
            )
            .child(
                line(
                    sheet.display_error(self.lang).unwrap_or_default(),
                    SHEET_ERROR_H,
                    p.error,
                )
                .mt(dp(GAP)),
            )
            .into_any()
    }

    pub(super) fn render_coordinates(&self, p: Skin, cx: &mut Context<Self>) -> gpui::AnyElement {
        let t = strings::text(self.lang);
        let info = form_button(
            "coordinate-info",
            if self.show_coordinate_help {
                t.back
            } else {
                t.info
            },
            false,
            p,
        )
        .w(dp(COORDINATE_TOOL_W))
        .h(dp(FORM_TITLE_H))
        .on_click(cx.listener(|this, _, _, cx| {
            this.toggle_coordinate_help();
            cx.notify();
        }));
        let content = div()
            .size_full()
            .flex()
            .flex_col()
            .gap(dp(GAP_SECTION))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .h(dp(FORM_TITLE_H))
                    .flex_shrink_0()
                    .child(heading(t.title, FORM_TITLE_H, p))
                    .child(info),
            );
        if self.show_coordinate_help {
            return content
                .child(
                    div()
                        .id("coordinate-help-scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .p(dp(PAD_PANEL))
                        .border_1()
                        .border_color(tint(p.border))
                        .bg(tint(p.control_bg))
                        .text_color(tint(p.control_text))
                        .line_height(dp(FIELD_LABEL_H))
                        .child(coordinate_help_text(self.lang)),
                )
                .into_any();
        }

        let regions = CoordinateSession::regions();
        let region_index = regions
            .iter()
            .position(|r| r.id == self.coordinates.region().as_str())
            .unwrap_or(0);
        let region = self.combo(
            Picker::Region,
            region_index,
            regions.len(),
            |i| regions[i].name(self.lang).into(),
            p,
            cx,
        );
        let templates = self.coordinates.templates();
        let selected = match self.coordinates.selection() {
            CoordinateTemplateSelection::Custom => None,
            CoordinateTemplateSelection::Template(id) => {
                templates.iter().position(|template| template.id == *id)
            }
        };
        let template = self.combo(
            Picker::Template,
            selected.map_or(0, |i| i + 1),
            templates.len() + 1,
            |i| {
                if i == 0 {
                    t.custom.into()
                } else {
                    strings::template_name(self.lang, templates[i - 1].name).into()
                }
            },
            p,
            cx,
        );
        let choices = div()
            .grid()
            .grid_cols(2)
            .gap(dp(GAP_SECTION))
            .child(labeled(t.region, region, p))
            .child(labeled(t.template, template, p));

        let source = coordinate_text::source(&self.coordinates, &templates, self.lang);
        let reset = form_button("coordinate-reset", t.reset, false, p)
            .w(dp(COORDINATE_TOOL_W))
            .h(dp(FIELD_H))
            .on_click(cx.listener(|this, _, _, cx| {
                this.coordinates.reset_definition();
                this.selections[input_index(InputTarget::CoordinateDefinition)] =
                    Selection::default();
                this.marked_ranges[input_index(InputTarget::CoordinateDefinition)] = None;
                cx.notify();
            }));
        let definition = div()
            .flex()
            .flex_col()
            .gap(dp(GAP_HAIRLINE))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .h(dp(FIELD_H))
                    .child(line(t.definition, FIELD_H, p.muted))
                    .child(reset),
            )
            .child(self.render_input(InputTarget::CoordinateDefinition, "", p, cx))
            .child(caption(source, p));
        let fields = [
            (CoordinateInputField::Latitude, t.latitude),
            (CoordinateInputField::Longitude, t.longitude),
            (CoordinateInputField::Height, t.height),
        ];
        let inputs =
            div()
                .grid()
                .grid_cols(3)
                .gap(dp(GAP_SECTION))
                .children(fields.map(|(field, name)| {
                    self.render_input(InputTarget::Coordinate(field), name, p, cx)
                }));
        let (northing, easting, error) = match self.coordinates.result() {
            Some(Ok(point)) => (
                coordinate_text::value(point.northing_m),
                coordinate_text::value(point.easting_m),
                String::new(),
            ),
            Some(Err(error)) => (
                String::new(),
                String::new(),
                strings::error(self.lang, error),
            ),
            None => Default::default(),
        };
        let results = div().grid().grid_cols(2).gap(dp(GAP_SECTION)).children(
            [(t.northing, northing), (t.easting, easting)].map(|(name, value)| {
                labeled(
                    name,
                    line(value, FIELD_H, p.control_text)
                        .px(dp(PAD_PANEL))
                        .bg(tint(p.control_bg))
                        .border_1()
                        .border_color(tint(p.border)),
                    p,
                )
            }),
        );
        content
            .child(choices)
            .child(definition)
            .child(inputs)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(dp(GAP_TIGHT))
                    .child(self.calculate_button(p, cx))
                    .child(line(error, FIELD_LABEL_H, p.error)),
            )
            .child(results)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(dp(GAP_HAIRLINE))
                    .child(caption(t.accuracy, p))
                    .child(caption(t.session, p)),
            )
            .into_any()
    }
}

fn combo_arrow(open: bool, p: Skin) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let center = bounds.center();
            let half = dp(COMBO_ARROW_MIN_HALF).to_pixels(window.rem_size());
            let dy =
                dp(COMBO_ARROW_MIN_H).to_pixels(window.rem_size()) * if open { -1. } else { 1. };
            let mut arrow = gpui::PathBuilder::stroke(px(1.));
            arrow.move_to(point(center.x - half, center.y - dy));
            arrow.line_to(point(center.x, center.y + dy));
            arrow.line_to(point(center.x + half, center.y - dy));
            if let Ok(path) = arrow.build() {
                window.paint_path(path, tint(p.control_text));
            }
        },
    )
    .w(dp(COMBO_ARROW_MIN_W + GAP))
    .h_full()
    .flex_shrink_0()
}

fn form_button(
    id: &'static str,
    text: &'static str,
    primary: bool,
    p: Skin,
) -> gpui::Stateful<Div> {
    let pressed = classic::key_face(p, KeyStyle::Normal, true, true, false, primary);
    classic_button(text, KeyStyle::Normal, true, primary, p)
        .id(id)
        .active(|s| s.bg(tint(pressed.fill)))
}

fn line(text: impl Into<SharedString>, h: f32, ink: u32) -> Div {
    div()
        .h(dp(h))
        .line_height(dp(h))
        .text_color(tint(ink))
        .truncate()
        .child(text.into())
}

fn heading(text: impl Into<SharedString>, h: f32, p: Skin) -> Div {
    line(text, h, p.text)
        .text_size(dp(FONT_TITLE as f32))
        .font_weight(FontWeight::SEMIBOLD)
}

fn caption(text: impl Into<SharedString>, p: Skin) -> Div {
    line(text, FIELD_LABEL_H, p.muted).text_size(dp(FONT_SMALL as f32))
}

fn labeled(label: &'static str, field: impl IntoElement, p: Skin) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(dp(GAP_HAIRLINE))
        .child(line(label, FIELD_LABEL_H, p.muted))
        .child(field)
}

fn form(title: &'static str, combo: Div, p: Skin) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(heading(title, FORM_TITLE_H, p).mb(dp(GAP)))
        .child(combo.mb(dp(GAP_SECTION)))
}

fn result_box(
    value: String,
    invalid: bool,
    offset: f32,
    height: f32,
    p: Skin,
    window: &Window,
    slide: Option<ModeSlide>,
) -> Div {
    // Measure against the fixed form being revealed, even on the first frame.
    let width = slide.map_or(window.viewport_size(), |s| s.target).width
        / dp(1.).to_pixels(window.rem_size());
    let available = width - SIDEBAR_W - MARGIN * 3. - offset - 2. * PAD_RESULT;
    let font = fit_font(
        window,
        &value,
        available,
        &[FONT_DISPLAY_MID, FONT_DISPLAY_SMALL],
    );
    line(value, height, if invalid { p.error } else { p.text })
        .text_size(font)
        .text_right()
        .px(dp(PAD_RESULT - 1.))
        .bg(tint(p.display_bg))
        .border_1()
        .border_color(tint(p.border))
        .rounded(dp(RADIUS_CONTROL))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_navigation_reaches_every_region_without_wrapping() {
        let count = CoordinateSession::regions().len();
        let last = count - 1;
        assert_eq!(next_row("home", last, count), Some(0));
        assert_eq!(next_row("up", 0, count), Some(0));
        assert_eq!(next_row("end", 0, count), Some(last));
        assert_eq!(next_row("down", last, count), Some(last));
        assert_eq!(next_row("pageup", 1, count), Some(0));
        assert_eq!(next_row("pagedown", last - 1, count), Some(last));
        for row in 0..last {
            assert_eq!(next_row("down", row, count), Some(row + 1));
            assert_eq!(next_row("up", row + 1, count), Some(row));
        }
    }
}
