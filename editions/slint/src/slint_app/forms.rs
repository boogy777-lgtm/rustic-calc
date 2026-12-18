//! Map native Slint editors to the same rows and columns as src/views/.
use super::*;
use crate::{classic::metrics::*, BoxSpec};

fn rect(left: f32, top: f32, w: f32, h: f32) -> BoxSpec {
    BoxSpec { left, top, w, h }
}

fn labeled(field: &mut FieldSpec, x: f32, y: f32, w: f32, h: f32) {
    field.caption = rect(x, y, w, FIELD_LABEL_H);
    field.bounds = rect(x, y + FIELD_LABEL_H + GAP_HAIRLINE, w, h);
}

fn heading(field: &mut FieldSpec, x: f32, w: f32) {
    field.caption = rect(x, MARGIN, w, FORM_TITLE_H);
    field.heading = true;
}

const INPUT_TOP: f32 = MARGIN + FORM_TITLE_H + GAP + FIELD_H + GAP_SECTION;
const LINE: f32 = FIELD_LABEL_H + GAP_HAIRLINE + FIELD_H;

pub(super) fn arrange(mode: Mode, fields: &mut [FieldSpec]) -> BoxSpec {
    let (width, height) = classic::mode_client_size(mode, 0);
    let x = MARGIN * 2. + SIDEBAR_W;
    let w = width as f32 - x - MARGIN;
    let mut status = BoxSpec::default();
    let mut row = 0;
    let shift = fields.iter().any(|f| f.id == ID_OPERATION);
    for f in fields {
        match mode {
            Mode::Coordinates => coordinates(f, width as f32, height as f32, &mut status),
            Mode::UnitConversion => conversion(f, x, w),
            Mode::DateCalculation | Mode::Worksheet(_)
                if matches!(f.id, ID_DATE_MODE | ID_WORKSHEET_TARGET) =>
            {
                heading(f, x, w);
                f.bounds = rect(x, MARGIN + FORM_TITLE_H + GAP, w, FIELD_H);
            }
            Mode::DateCalculation => {
                let action_y = INPUT_TOP + (if shift { 2. } else { 1. }) * (LINE + DATE_GAP_ROW);
                match f.id {
                    ID_FROM => labeled(f, x, INPUT_TOP, FORM_COL_W, FIELD_H),
                    ID_TO | ID_OPERATION => labeled(
                        f,
                        x + FORM_COL_W + FORM_COL_GAP,
                        INPUT_TOP,
                        FORM_COL_W,
                        FIELD_H,
                    ),
                    ID_YEARS..=ID_DAYS => labeled(
                        f,
                        x + (f.id - ID_YEARS) as f32 * DATE_FIELD_STEP,
                        INPUT_TOP + LINE + DATE_GAP_ROW,
                        DATE_FIELD_W,
                        FIELD_H,
                    ),
                    0 => {
                        f.bounds = rect(x, action_y, FORM_ACTION_W, FORM_ACTION_H);
                        status = rect(
                            x + FORM_ACTION_W + GAP_FORM,
                            action_y,
                            w - FORM_ACTION_W - GAP_FORM,
                            DATE_ERROR_H,
                        );
                    }
                    _ => {
                        let top = action_y
                            + FORM_ACTION_H
                            + GAP_SECTION
                            + (f.id - ID_DATE_RESULT_BASE) as f32
                                * (FIELD_LABEL_H + GAP_HAIRLINE + RESULT_SMALL_H + GAP_FORM);
                        labeled(f, x, top, w, RESULT_SMALL_H);
                    }
                }
            }
            Mode::Worksheet(_) => {
                let y = INPUT_TOP + GAP_BLOCK + row as f32 * (FIELD_H + SHEET_ROW_GAP);
                match f.id {
                    0 => {
                        f.bounds = rect(
                            x,
                            y + FIELD_LABEL_H + GAP_HAIRLINE,
                            FORM_ACTION_W,
                            FORM_ACTION_H,
                        );
                        status = rect(x, f.bounds.top + FORM_ACTION_H + GAP, w, SHEET_ERROR_H);
                    }
                    ID_WORKSHEET_RESULT => labeled(
                        f,
                        x + SHEET_RESULT_OFFSET,
                        y,
                        w - SHEET_RESULT_OFFSET,
                        RESULT_H,
                    ),
                    _ => {
                        f.caption = rect(x, y, SHEET_LABEL_W, FIELD_H);
                        f.bounds = rect(x + SHEET_FIELD_OFFSET, y, w - SHEET_FIELD_OFFSET, FIELD_H);
                        row += 1;
                    }
                }
            }
            _ => {}
        }
    }
    status
}

fn conversion(f: &mut FieldSpec, x: f32, w: f32) {
    let from = INPUT_TOP + LINE + GAP;
    let result = from + FIELD_H + GAP_BLOCK;
    let to = result + FIELD_LABEL_H + GAP_HAIRLINE + RESULT_H + GAP;
    let panel = to + FIELD_H + GAP_SECTION;
    let inner_x = x + PAD_PANEL;
    let inner_w = w - 2. * PAD_PANEL;
    let label = panel + PAD_PANEL + FIELD_LABEL_H + GAP;
    let values = label + LINE + GAP_BLOCK;
    match f.id {
        ID_UNIT_CATEGORY => {
            heading(f, x, w);
            f.bounds = rect(x, MARGIN + FORM_TITLE_H + GAP, w, FIELD_H);
        }
        ID_UNIT_VALUE => labeled(f, x, INPUT_TOP, w, FIELD_H),
        ID_UNIT_FROM => f.bounds = rect(x, from, w, FIELD_H),
        ID_UNIT_RESULT => labeled(f, x, result, w, RESULT_H),
        ID_UNIT_TO => f.bounds = rect(x, to, w, FIELD_H),
        ID_LOOP_PANEL => {
            f.panel = true;
            f.heading = true;
            f.bounds = rect(
                x,
                panel,
                w,
                values + SELECTOR_ITEM_H + 2. * (GAP_HAIRLINE + FIELD_LABEL_H) + PAD_PANEL - panel,
            );
            f.caption = rect(inner_x, panel + PAD_PANEL, inner_w, FIELD_LABEL_H);
        }
        ID_LOOP_VOLTAGE | ID_LOOP_CURRENT => {
            let column = (inner_w - GAP_FORM) / 2.;
            let left = inner_x
                + if f.id == ID_LOOP_VOLTAGE {
                    0.
                } else {
                    column + GAP_FORM
                };
            labeled(f, left, label, column, FIELD_H);
        }
        _ => {
            f.note = true;
            f.heading = f.id == ID_LOOP_RESULT_BASE;
            let top = if f.heading {
                values
            } else {
                values
                    + SELECTOR_ITEM_H
                    + GAP_HAIRLINE
                    + (f.id - ID_LOOP_RESULT_BASE - 1) as f32 * (GAP_HAIRLINE + FIELD_LABEL_H)
            };
            f.bounds = rect(
                inner_x,
                top,
                inner_w,
                if f.heading {
                    SELECTOR_ITEM_H
                } else {
                    FIELD_LABEL_H
                },
            );
        }
    }
}

fn coordinates(f: &mut FieldSpec, width: f32, height: f32, status: &mut BoxSpec) {
    let w = width - 2. * MARGIN;
    let title_w = w - COORDINATE_TOOL_W - GAP_FORM;
    let tool = width - MARGIN - COORDINATE_TOOL_W;
    let choices = MARGIN + FORM_TITLE_H + GAP_SECTION;
    let definition = choices + LINE + GAP_SECTION;
    let source = definition + FIELD_H + GAP_HAIRLINE + COORDINATE_EDITOR_H + GAP_HAIRLINE;
    let inputs = source + FIELD_LABEL_H + GAP_SECTION;
    let action = inputs + LINE + GAP_SECTION;
    let results = action + FORM_ACTION_H + GAP_TIGHT + FIELD_LABEL_H + GAP_SECTION;
    let notes = results + LINE + GAP_SECTION;
    let half = (w - GAP_SECTION) / 2.;
    let third = (w - 2. * GAP_SECTION) / 3.;
    match f.command {
        ID_COORD_INFO => f.bounds = rect(tool, MARGIN, COORDINATE_TOOL_W, FORM_TITLE_H),
        ID_COORD_RESET => f.bounds = rect(tool, definition, COORDINATE_TOOL_W, FIELD_H),
        ID_CALCULATE => {
            f.bounds = rect(MARGIN, action, FORM_ACTION_W, FORM_ACTION_H);
            *status = rect(MARGIN, action + FORM_ACTION_H + GAP_TIGHT, w, FIELD_LABEL_H);
        }
        _ => match f.id {
            ID_COORD_TITLE => heading(f, MARGIN, title_w),
            ID_COORD_HELP => f.bounds = rect(MARGIN, choices, w, height - choices - MARGIN),
            ID_COORD_REGION | ID_COORD_TEMPLATE => labeled(
                f,
                MARGIN + (f.id - ID_COORD_REGION) as f32 * (half + GAP_SECTION),
                choices,
                half,
                FIELD_H,
            ),
            ID_COORD_DEFINITION => {
                f.caption = rect(MARGIN, definition, title_w, FIELD_H);
                f.bounds = rect(
                    MARGIN,
                    definition + FIELD_H + GAP_HAIRLINE,
                    w,
                    COORDINATE_EDITOR_H,
                );
            }
            ID_COORD_LATITUDE..=ID_COORD_HEIGHT => labeled(
                f,
                MARGIN + (f.id - ID_COORD_LATITUDE) as f32 * (third + GAP_SECTION),
                inputs,
                third,
                FIELD_H,
            ),
            ID_COORD_NORTHING | ID_COORD_EASTING => {
                f.readonly = true;
                labeled(
                    f,
                    MARGIN + (f.id - ID_COORD_NORTHING) as f32 * (half + GAP_SECTION),
                    results,
                    half,
                    FIELD_H,
                );
            }
            _ => {
                f.note = true;
                let top = if f.id == ID_COORD_SOURCE {
                    source
                } else {
                    notes + (f.id - ID_COORD_ACCURACY) as f32 * (FIELD_LABEL_H + GAP_HAIRLINE)
                };
                f.bounds = rect(MARGIN, top, w, FIELD_LABEL_H);
            }
        },
    }
}
