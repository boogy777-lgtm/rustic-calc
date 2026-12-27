use std::{cell::RefCell, rc::Rc, time::Duration};

use rustic_calc_app::{
    actions::{self, Action, KeySpec, KeyStyle},
    coordinate_session::{CoordinateInputField, CoordinateSession, CoordinateTemplateSelection},
    date::{DateError, DateField, DateMode, DateOperation, DateOutcome, DateSession},
    engine::{self, Mode, StatsState, WorksheetKind},
    i18n::{self, Lang, Text},
    keypad::{
        action_for_char, action_for_key, apply_statistics, ArithmeticSession, KeyInput,
        ProgrammerSession,
    },
    startup::{mode_index, mode_shortcut, LaunchOptions, ThemeMode, MODES},
    unit_session::{ConversionResult, DcsLoopError, UnitField, UnitIndex, UnitSession},
    units::{self, Date},
    worksheet::WorksheetSession,
};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::{
    classic::{self, coordinate_text, metrics, palette, Command},
    presentation, AppWindow, Classic, FieldSpec, KeyCell, Palette,
};

mod forms;
mod menu;

const ID_DATE_MODE: i32 = 300;
const ID_FROM: i32 = 301;
const ID_TO: i32 = 302;
const ID_OPERATION: i32 = 303;
const ID_YEARS: i32 = 304;
const ID_MONTHS: i32 = 305;
const ID_DAYS: i32 = 306;
const ID_ANGLE: i32 = 320;
const ID_PROG_BASE: i32 = 321;
const ID_PROG_WORD: i32 = 322;
const ID_UNIT_CATEGORY: i32 = 330;
const ID_UNIT_FROM: i32 = 331;
const ID_UNIT_TO: i32 = 332;
const ID_UNIT_VALUE: i32 = 333;
const ID_LOOP_VOLTAGE: i32 = 334;
const ID_LOOP_CURRENT: i32 = 335;
const ID_WORKSHEET_TARGET: i32 = 350;
const ID_WORKSHEET_FIELD_BASE: i32 = 360;
const ID_COORD_REGION: i32 = 400;
const ID_COORD_TEMPLATE: i32 = 401;
const ID_COORD_DEFINITION: i32 = 402;
const ID_COORD_LATITUDE: i32 = 403;
const ID_COORD_LONGITUDE: i32 = 404;
const ID_COORD_HEIGHT: i32 = 405;
const ID_COORD_NORTHING: i32 = 406;
const ID_COORD_EASTING: i32 = 407;
const ID_LOOP_PANEL: i32 = 429;
const ID_UNIT_RESULT: i32 = 430;
const ID_LOOP_RESULT_BASE: i32 = 431;
const ID_DATE_RESULT_BASE: i32 = 440;
const ID_WORKSHEET_RESULT: i32 = 450;
const ID_COORD_SOURCE: i32 = 460;
const ID_COORD_ACCURACY: i32 = 461;
const ID_COORD_SESSION: i32 = 462;
const ID_COORD_TITLE: i32 = 463;
const ID_COORD_HELP: i32 = 464;
const ID_CALCULATE: i32 = -100;
const ID_COORD_RESET: i32 = -101;
const ID_COORD_INFO: i32 = -102;
const ID_PRIMARY_KEY_BASE: i32 = 0;
const ID_SECONDARY_KEY_BASE: i32 = 1000;
const ID_BIT_KEY_BASE: i32 = 2000;

struct AppState {
    mode: Mode,
    lang: Lang,
    theme: ThemeMode,
    system_dark: bool,
    grouping: bool,
    show_history: bool,
    show_about: bool,
    show_help: bool,
    show_coordinate_help: bool,
    memory: f64,
    standard: ArithmeticSession,
    scientific: ArithmeticSession,
    programmer: ProgrammerSession,
    statistics: StatsState,
    sidebar: StatsState,
    unit: UnitSession,
    date: DateSession,
    worksheets: [WorksheetSession; 4],
    coordinates: CoordinateSession,
    field_model: Rc<VecModel<FieldSpec>>,
    key_model: Rc<VecModel<KeyCell>>,
    secondary_key_model: Rc<VecModel<KeyCell>>,
    bit_model: Rc<VecModel<KeyCell>>,
}

impl AppState {
    fn new(options: &LaunchOptions) -> Self {
        Self::with_today(options, today())
    }

    fn with_today(options: &LaunchOptions, today: Date) -> Self {
        let kinds = [
            WorksheetKind::Mortgage,
            WorksheetKind::VehicleLease,
            WorksheetKind::FuelMpg,
            WorksheetKind::FuelL100,
        ];
        Self {
            mode: options.mode,
            lang: options.lang,
            theme: options.theme,
            system_dark: false,
            grouping: classic::DEFAULT_GROUPING,
            show_history: classic::DEFAULT_HISTORY,
            show_about: false,
            show_help: false,
            show_coordinate_help: false,
            memory: 0.0,
            standard: ArithmeticSession::new(false),
            scientific: ArithmeticSession::new(true),
            programmer: ProgrammerSession::new(),
            statistics: StatsState::new(),
            sidebar: StatsState::new(),
            unit: UnitSession::new(),
            date: DateSession::new(today),
            worksheets: kinds.map(WorksheetSession::new),
            coordinates: CoordinateSession::new(),
            field_model: Rc::new(VecModel::default()),
            key_model: Rc::new(VecModel::default()),
            secondary_key_model: Rc::new(VecModel::default()),
            bit_model: Rc::new(VecModel::default()),
        }
    }

    fn text(&self) -> &'static Text {
        self.lang.text()
    }

    fn worksheet_index(kind: WorksheetKind) -> usize {
        match kind {
            WorksheetKind::Mortgage => 0,
            WorksheetKind::VehicleLease => 1,
            WorksheetKind::FuelMpg => 2,
            WorksheetKind::FuelL100 => 3,
        }
    }

    fn worksheet(&self) -> Option<&WorksheetSession> {
        let Mode::Worksheet(kind) = self.mode else {
            return None;
        };
        self.worksheets.get(Self::worksheet_index(kind))
    }

    fn worksheet_mut(&mut self) -> Option<&mut WorksheetSession> {
        let Mode::Worksheet(kind) = self.mode else {
            return None;
        };
        self.worksheets.get_mut(Self::worksheet_index(kind))
    }

    fn set_mode_index(&mut self, index: i32) {
        self.mode = MODES
            .get(index.max(0) as usize)
            .copied()
            .unwrap_or(Mode::Standard);
        self.show_coordinate_help = false;
        self.show_history = false;
    }

    fn set_field_text(&mut self, id: i32, value: String) {
        match self.mode {
            Mode::DateCalculation => {
                let field = match id {
                    ID_FROM => Some(DateField::From),
                    ID_TO => Some(DateField::To),
                    ID_YEARS => Some(DateField::Years),
                    ID_MONTHS => Some(DateField::Months),
                    ID_DAYS => Some(DateField::Days),
                    _ => None,
                };
                if let Some(field) = field {
                    self.date.set_text(field, value);
                }
            }
            Mode::UnitConversion => match id {
                ID_UNIT_VALUE => self.unit.set_text(UnitField::Value, value),
                ID_UNIT_RESULT => self.unit.set_text(UnitField::ConvertedValue, value),
                ID_LOOP_VOLTAGE => self.unit.set_text(UnitField::LoopVoltage, value),
                ID_LOOP_CURRENT => self.unit.set_text(UnitField::LoopCurrentMa, value),
                _ => {}
            },
            Mode::Worksheet(_) => {
                if let Some(session) = self.worksheet_mut() {
                    let index = id - ID_WORKSHEET_FIELD_BASE;
                    if let Some(field) = session.fields().get(index.max(0) as usize).copied() {
                        session.set_text(field, value);
                    }
                }
            }
            Mode::Coordinates => match id {
                ID_COORD_DEFINITION => self.coordinates.set_definition(value),
                ID_COORD_LATITUDE => self
                    .coordinates
                    .set_text(CoordinateInputField::Latitude, value),
                ID_COORD_LONGITUDE => self
                    .coordinates
                    .set_text(CoordinateInputField::Longitude, value),
                ID_COORD_HEIGHT => self
                    .coordinates
                    .set_text(CoordinateInputField::Height, value),
                _ => {}
            },
            _ => {}
        }
    }

    fn set_selection(&mut self, id: i32, index: i32) {
        let index = index.max(0) as usize;
        match id {
            ID_DATE_MODE => self.date.set_mode(if index == 1 {
                DateMode::Shift
            } else {
                DateMode::Difference
            }),
            ID_OPERATION => self.date.set_operation(if index == 1 {
                DateOperation::Subtract
            } else {
                DateOperation::Add
            }),
            ID_ANGLE => {
                if let Some((angle, _)) = classic::angles(self.text()).get(index) {
                    self.scientific.angle = *angle;
                }
            }
            ID_PROG_BASE => {
                if let Some((base, _)) = classic::bases(self.text()).get(index) {
                    self.programmer
                        .apply(Action::ProgBase(*base), &mut self.memory);
                }
            }
            ID_PROG_WORD => {
                if let Some((word, _)) = classic::words(self.text()).get(index) {
                    self.programmer
                        .apply(Action::ProgWord(*word), &mut self.memory);
                }
            }
            ID_UNIT_CATEGORY => {
                if let Some(category) = self.unit.categories().get(index) {
                    let _ = self.unit.select_category(category.id);
                }
            }
            ID_UNIT_FROM => {
                let _ = self.unit.select_from(UnitIndex::new(index));
            }
            ID_UNIT_TO => {
                let _ = self.unit.select_to(UnitIndex::new(index));
            }
            ID_WORKSHEET_TARGET => {
                if let Some(target) = self
                    .worksheet()
                    .and_then(|session| session.target_options().get(index).copied())
                {
                    if let Some(session) = self.worksheet_mut() {
                        session.set_target(target);
                    }
                }
            }
            ID_COORD_REGION => {
                if let Some(region) = CoordinateSession::regions().get(index) {
                    let _ = self.coordinates.select_region(region.id);
                }
            }
            ID_COORD_TEMPLATE => {
                if index == 0 {
                    self.coordinates.select_custom();
                } else if let Some(template) = self.coordinates.templates().get(index - 1) {
                    let _ = self.coordinates.select_template(template.id.clone());
                }
            }
            _ => {}
        }
    }

    fn calculate(&mut self) {
        match self.mode {
            Mode::DateCalculation => {
                self.date.calculate();
            }
            Mode::Worksheet(_) => {
                if let Some(session) = self.worksheet_mut() {
                    let _ = session.calculate();
                }
            }
            Mode::Coordinates => {
                let _ = self.coordinates.calculate();
            }
            _ => {}
        }
    }

    fn apply_action(&mut self, action: Action) {
        match self.mode {
            Mode::Standard => self.standard.apply(action, self.lang, &mut self.memory),
            Mode::Scientific => self.scientific.apply(action, self.lang, &mut self.memory),
            Mode::Programmer => self.programmer.apply(action, &mut self.memory),
            Mode::Statistics
            | Mode::UnitConversion
            | Mode::DateCalculation
            | Mode::Worksheet(_) => {
                let stats = if self.mode == Mode::Statistics {
                    &mut self.statistics
                } else {
                    &mut self.sidebar
                };
                let current = stats.current_value();
                apply_statistics(action, self.lang, stats, &mut self.memory, current);
            }
            _ => {}
        }
    }

    fn invoke_command(&mut self, command: i32) {
        match command {
            ID_CALCULATE => self.calculate(),
            ID_COORD_RESET if self.mode == Mode::Coordinates => {
                self.coordinates.reset_definition();
            }
            ID_COORD_INFO if self.mode == Mode::Coordinates => {
                self.show_coordinate_help = !self.show_coordinate_help;
            }
            _ if (ID_BIT_KEY_BASE..ID_BIT_KEY_BASE + 64).contains(&command)
                && self.mode == Mode::Programmer =>
            {
                self.programmer.apply(
                    Action::ProgBit((command - ID_BIT_KEY_BASE) as u32),
                    &mut self.memory,
                );
            }
            _ if command >= ID_SECONDARY_KEY_BASE => {
                let index = (command - ID_SECONDARY_KEY_BASE) as usize;
                if let Some(spec) = secondary_key_specs(self.mode, self.text()).get(index) {
                    self.apply_action(spec.action);
                }
            }
            _ if command >= ID_PRIMARY_KEY_BASE => {
                let index = (command - ID_PRIMARY_KEY_BASE) as usize;
                if let Some(spec) = primary_key_specs(self.mode, self.text()).get(index) {
                    self.apply_action(spec.action);
                }
            }
            _ => {}
        }
    }

    fn fields(&self) -> Vec<FieldSpec> {
        let t = self.text();
        let mut fields = match self.mode {
            Mode::Standard => Vec::new(),
            Mode::Scientific => vec![selection(
                ID_ANGLE,
                i18n::category(self.lang, "Angle"),
                &classic::angles(t),
                self.scientific.angle,
            )],
            Mode::Programmer => vec![
                selection(
                    ID_PROG_BASE,
                    t.base,
                    &classic::bases(t),
                    self.programmer.state.base,
                ),
                selection(
                    ID_PROG_WORD,
                    t.word_size,
                    &classic::words(t),
                    self.programmer.state.word,
                ),
            ],
            Mode::Statistics => Vec::new(),
            Mode::UnitConversion => self.unit_fields(),
            Mode::DateCalculation => self.date_fields(),
            Mode::Worksheet(_) => self.worksheet_fields(),
            Mode::Coordinates => self.coordinate_fields(),
        };
        self.for_each_result(|id, value| {
            if let Some(field) = fields
                .iter_mut()
                .find(|field| field.id == id && field.kind == 2)
            {
                field.value = value.into();
            }
        });
        fields
    }

    fn unit_fields(&self) -> Vec<FieldSpec> {
        let t = self.text();
        let category = self.unit.category();
        let category_options = self
            .unit
            .categories()
            .iter()
            .map(|item| i18n::category(self.lang, item.name).to_owned())
            .collect();
        let unit_options = category
            .units
            .iter()
            .map(|item| i18n::unit(self.lang, item.name).to_owned())
            .collect::<Vec<_>>();
        let mut fields = vec![
            field(
                ID_UNIT_CATEGORY,
                t.unit_title,
                "",
                1,
                category_options,
                self.unit.category_index(),
                -1,
            ),
            field(
                ID_UNIT_VALUE,
                self.unit_caption(UnitField::Value),
                self.unit.conversion_text(UnitField::Value, self.grouping),
                0,
                Vec::new(),
                0,
                -1,
            ),
            field(
                ID_UNIT_FROM,
                t.from,
                "",
                1,
                unit_options.clone(),
                self.unit.from_index().get(),
                -1,
            ),
            field(
                ID_UNIT_RESULT,
                self.unit_caption(UnitField::ConvertedValue),
                self.unit
                    .conversion_text(UnitField::ConvertedValue, self.grouping),
                0,
                Vec::new(),
                0,
                -1,
            ),
            field(
                ID_UNIT_TO,
                t.to,
                "",
                1,
                unit_options,
                self.unit.to_index().get(),
                -1,
            ),
        ];

        if category.id == units::CategoryId::DcsSignals {
            fields.extend([
                field(ID_LOOP_PANEL, t.dcs_loop_title, "", 2, Vec::new(), 0, -1),
                field(
                    ID_LOOP_VOLTAGE,
                    t.dcs_loop_voltage,
                    self.unit.text(UnitField::LoopVoltage),
                    0,
                    Vec::new(),
                    0,
                    -1,
                ),
                field(
                    ID_LOOP_CURRENT,
                    t.dcs_loop_current,
                    self.unit.text(UnitField::LoopCurrentMa),
                    0,
                    Vec::new(),
                    0,
                    -1,
                ),
                field(ID_LOOP_RESULT_BASE, "R", "", 2, Vec::new(), 0, -1),
                field(ID_LOOP_RESULT_BASE + 1, "P", "", 2, Vec::new(), 0, -1),
                field(ID_LOOP_RESULT_BASE + 2, "E24", "", 2, Vec::new(), 0, -1),
            ]);
        }
        fields
    }

    fn date_fields(&self) -> Vec<FieldSpec> {
        let t = self.text();
        let mut fields = vec![
            field(
                ID_DATE_MODE,
                t.date_title,
                "",
                1,
                vec![t.date_diff_mode.to_owned(), t.date_shift_mode.to_owned()],
                usize::from(self.date.mode() == DateMode::Shift),
                -1,
            ),
            field(
                ID_FROM,
                t.from,
                self.date.text(DateField::From),
                0,
                Vec::new(),
                0,
                -1,
            ),
        ];
        match self.date.mode() {
            DateMode::Difference => fields.push(field(
                ID_TO,
                t.to,
                self.date.text(DateField::To),
                0,
                Vec::new(),
                0,
                -1,
            )),
            DateMode::Shift => fields.extend([
                field(
                    ID_OPERATION,
                    t.operation,
                    "",
                    1,
                    vec![t.add.to_owned(), t.subtract.to_owned()],
                    usize::from(self.date.operation() == DateOperation::Subtract),
                    -1,
                ),
                field(
                    ID_YEARS,
                    t.years,
                    self.date.text(DateField::Years),
                    0,
                    Vec::new(),
                    0,
                    -1,
                ),
                field(
                    ID_MONTHS,
                    t.months,
                    self.date.text(DateField::Months),
                    0,
                    Vec::new(),
                    0,
                    -1,
                ),
                field(
                    ID_DAYS,
                    t.days,
                    self.date.text(DateField::Days),
                    0,
                    Vec::new(),
                    0,
                    -1,
                ),
            ]),
        }
        fields.push(field(0, t.calculate, "", 5, Vec::new(), 0, ID_CALCULATE));

        match self.date.mode() {
            DateMode::Difference => {
                fields.extend([
                    field(ID_DATE_RESULT_BASE, t.diff_ymwd, "", 2, Vec::new(), 0, -1),
                    field(
                        ID_DATE_RESULT_BASE + 1,
                        t.diff_days,
                        "",
                        2,
                        Vec::new(),
                        0,
                        -1,
                    ),
                ]);
            }
            DateMode::Shift => {
                fields.push(field(
                    ID_DATE_RESULT_BASE,
                    t.result_date,
                    "",
                    2,
                    Vec::new(),
                    0,
                    -1,
                ));
            }
        }
        fields
    }

    fn worksheet_fields(&self) -> Vec<FieldSpec> {
        let Some(session) = self.worksheet() else {
            return Vec::new();
        };
        let t = self.text();
        let target_options = session
            .target_options()
            .iter()
            .map(|field| field.label(self.lang).to_owned())
            .collect::<Vec<_>>();
        let target_index = session
            .target_options()
            .iter()
            .position(|field| *field == session.target())
            .unwrap_or(0);
        let mut fields = vec![field(
            ID_WORKSHEET_TARGET,
            t.worksheet_title,
            "",
            1,
            target_options,
            target_index,
            -1,
        )];
        fields.extend(
            session
                .fields()
                .iter()
                .enumerate()
                .filter(|(_, field)| **field != session.target())
                .map(|(index, worksheet_field)| {
                    field(
                        ID_WORKSHEET_FIELD_BASE + index as i32,
                        worksheet_field.label(self.lang),
                        session.text(*worksheet_field).unwrap_or(""),
                        0,
                        Vec::new(),
                        0,
                        -1,
                    )
                }),
        );
        fields.push(field(0, t.calculate, "", 5, Vec::new(), 0, ID_CALCULATE));
        fields.push(field(
            ID_WORKSHEET_RESULT,
            session.target().label(self.lang),
            "",
            2,
            Vec::new(),
            0,
            -1,
        ));
        fields
    }

    fn coordinate_fields(&self) -> Vec<FieldSpec> {
        let text = i18n::coordinates::text(self.lang);
        if self.show_coordinate_help {
            let help = coordinate_text::help(self.lang);
            return vec![
                field(ID_COORD_TITLE, text.title, "", 6, Vec::new(), 0, -1),
                field(ID_COORD_HELP, text.title, help, 4, Vec::new(), 0, -1),
                field(0, text.back, "", 5, Vec::new(), 0, ID_COORD_INFO),
            ];
        }

        let regions = CoordinateSession::regions()
            .iter()
            .map(|region| region.name(self.lang).to_owned())
            .collect::<Vec<_>>();
        let mut templates = vec![text.custom.to_owned()];
        templates.extend(
            self.coordinates
                .templates()
                .iter()
                .map(|template| i18n::coordinates::template_name(self.lang, template.name)),
        );
        let region_index = CoordinateSession::regions()
            .iter()
            .position(|region| region.id == self.coordinates.region().as_str())
            .unwrap_or(0);
        let template_index = match self.coordinates.selection() {
            CoordinateTemplateSelection::Custom => 0,
            CoordinateTemplateSelection::Template(id) => self
                .coordinates
                .templates()
                .iter()
                .position(|template| template.id == *id)
                .map(|index| index + 1)
                .unwrap_or(0),
        };
        vec![
            field(ID_COORD_TITLE, text.title, "", 6, Vec::new(), 0, -1),
            field(
                ID_COORD_REGION,
                text.region,
                "",
                1,
                regions,
                region_index,
                -1,
            ),
            field(
                ID_COORD_TEMPLATE,
                text.template,
                "",
                1,
                templates,
                template_index,
                -1,
            ),
            field(
                ID_COORD_DEFINITION,
                text.definition,
                self.coordinates.definition(),
                3,
                Vec::new(),
                0,
                -1,
            ),
            field(
                ID_COORD_LATITUDE,
                text.latitude,
                self.coordinates.text(CoordinateInputField::Latitude),
                0,
                Vec::new(),
                0,
                -1,
            ),
            field(
                ID_COORD_LONGITUDE,
                text.longitude,
                self.coordinates.text(CoordinateInputField::Longitude),
                0,
                Vec::new(),
                0,
                -1,
            ),
            field(
                ID_COORD_HEIGHT,
                text.height,
                self.coordinates.text(CoordinateInputField::Height),
                0,
                Vec::new(),
                0,
                -1,
            ),
            field(0, self.text().calculate, "", 5, Vec::new(), 0, ID_CALCULATE),
            field(1, text.reset, "", 5, Vec::new(), 0, ID_COORD_RESET),
            field(ID_COORD_NORTHING, text.northing, "", 2, Vec::new(), 0, -1),
            field(ID_COORD_EASTING, text.easting, "", 2, Vec::new(), 0, -1),
            field(ID_COORD_SOURCE, "", "", 2, Vec::new(), 0, -1),
            field(ID_COORD_ACCURACY, "", text.accuracy, 2, Vec::new(), 0, -1),
            field(ID_COORD_SESSION, "", text.session, 2, Vec::new(), 0, -1),
            field(2, text.info, "", 5, Vec::new(), 0, ID_COORD_INFO),
        ]
    }

    /// Visit only computed values. Input edits must not reconstruct dropdown
    /// options, translated labels or the models backing native editors.
    fn for_each_result(&self, mut update: impl FnMut(i32, String)) {
        match self.mode {
            Mode::UnitConversion => {
                for (id, field) in [
                    (ID_UNIT_VALUE, UnitField::Value),
                    (ID_UNIT_RESULT, UnitField::ConvertedValue),
                ] {
                    update(id, self.unit.conversion_text(field, self.grouping));
                }
                let Some(result) = self.unit.dcs_loop_result() else {
                    return;
                };
                let values = match result {
                    Ok(result) => [
                        format!(
                            "R = {}",
                            units::format_resistance(result.resistance, self.grouping)
                        ),
                        format!(
                            "P = {} W  ·  ≥ {} W",
                            engine::format_number(result.power, self.grouping),
                            engine::format_number(result.recommended_wattage, self.grouping)
                        ),
                        format!(
                            "E24: {} → {} mA",
                            units::format_resistance(result.standard_resistance, self.grouping),
                            engine::format_number(result.actual_current_ma, self.grouping)
                        ),
                    ],
                    Err(_) => [
                        "R = —".into(),
                        "P = —".into(),
                        self.text().loop_positive_values.into(),
                    ],
                };
                for (index, value) in values.into_iter().enumerate() {
                    update(ID_LOOP_RESULT_BASE + index as i32, value);
                }
            }
            Mode::DateCalculation => match self.date.mode() {
                DateMode::Difference => {
                    let (parts, days) = match self.date.result() {
                        Some(Ok(DateOutcome::Difference {
                            years,
                            months,
                            weeks,
                            days,
                            total_days,
                        })) => (
                            i18n::date_parts(self.lang, years, months, weeks, days),
                            format!("{total_days} {}", self.text().days_suffix),
                        ),
                        _ => (String::new(), String::new()),
                    };
                    update(ID_DATE_RESULT_BASE, parts);
                    update(ID_DATE_RESULT_BASE + 1, days);
                }
                DateMode::Shift => {
                    let value = match self.date.result() {
                        Some(Ok(DateOutcome::Shifted(date))) => units::format_date(date),
                        _ => String::new(),
                    };
                    update(ID_DATE_RESULT_BASE, value);
                }
            },
            Mode::Worksheet(_) => {
                if let Some(session) = self.worksheet() {
                    update(
                        ID_WORKSHEET_RESULT,
                        session.formatted_result(self.grouping).unwrap_or_default(),
                    );
                }
            }
            Mode::Coordinates if !self.show_coordinate_help => {
                let output = self
                    .coordinates
                    .result()
                    .and_then(|result| result.as_ref().ok());
                update(
                    ID_COORD_NORTHING,
                    output
                        .map(|point| coordinate_text::value(point.northing_m))
                        .unwrap_or_default(),
                );
                update(
                    ID_COORD_EASTING,
                    output
                        .map(|point| coordinate_text::value(point.easting_m))
                        .unwrap_or_default(),
                );
                let note = coordinate_text::source(
                    &self.coordinates,
                    &self.coordinates.templates(),
                    self.lang,
                );
                update(ID_COORD_SOURCE, note);
            }
            _ => {}
        }
    }

    fn refresh_result_fields(&self) {
        self.for_each_result(|id, value| {
            for row in 0..self.field_model.row_count() {
                let Some(mut current) = self.field_model.row_data(row) else {
                    continue;
                };
                let unit_field = unit_value_field(id);
                if current.id == id && (current.kind == 2 || unit_field.is_some()) {
                    let label = unit_field.map(|field| self.unit_caption(field));
                    if current.value.as_str() != value.as_str()
                        || label
                            .as_ref()
                            .is_some_and(|label| current.label.as_str() != *label)
                    {
                        current.value = value.into();
                        if let Some(label) = label {
                            current.label = label.into();
                        }
                        self.field_model.set_row_data(row, current);
                    }
                    break;
                }
            }
        });
    }

    fn result_text(&self) -> String {
        match self.mode {
            Mode::Standard => self.standard.display(self.lang, self.grouping),
            Mode::Scientific => self.scientific.display(self.lang, self.grouping),
            Mode::Programmer => self.programmer.display(self.lang),
            Mode::Statistics => i18n::runtime_error(self.lang, &self.statistics.display()),
            Mode::UnitConversion => self.unit_result(),
            Mode::DateCalculation => match self.date.result() {
                Some(Ok(DateOutcome::Difference { total_days, .. })) => {
                    format!("{total_days} {}", self.text().days_suffix)
                }
                Some(Ok(DateOutcome::Shifted(date))) => units::format_date(date),
                _ => String::new(),
            },
            Mode::Worksheet(_) => self
                .worksheet()
                .and_then(|session| session.formatted_result(self.grouping))
                .unwrap_or_default(),
            Mode::Coordinates => coordinate_text::copy(&self.coordinates, self.lang),
        }
    }

    fn unit_caption(&self, field: UnitField) -> String {
        let t = self.text();
        let label = if field == UnitField::Value {
            t.from
        } else {
            t.to
        };
        let error = if self.unit.input_field() != field {
            match self.unit.conversion_result() {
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
    }

    fn unit_result(&self) -> String {
        match self.unit.conversion_result() {
            ConversionResult::Value(value) if value.is_finite() => {
                engine::format_number(value, self.grouping)
            }
            _ => String::new(),
        }
    }

    fn expression(&self) -> String {
        match self.mode {
            Mode::Standard => self.standard.expression(self.grouping),
            Mode::Scientific => self.scientific.expression(self.grouping),
            Mode::Programmer => self.programmer.state.expression(),
            _ => String::new(),
        }
    }

    fn status(&self) -> (String, bool) {
        let t = self.text();
        match self.mode {
            Mode::Standard | Mode::Scientific => {
                let engine = if self.mode == Mode::Standard {
                    &self.standard.engine
                } else {
                    &self.scientific.engine
                };
                engine
                    .error
                    .as_deref()
                    .map(|error| (i18n::runtime_error(self.lang, error), true))
                    .unwrap_or_default()
            }
            Mode::Programmer => self
                .programmer
                .state
                .error
                .as_deref()
                .map(|error| (i18n::runtime_error(self.lang, error), true))
                .unwrap_or_default(),
            Mode::Statistics => self
                .statistics
                .error
                .as_deref()
                .map(|error| (i18n::runtime_error(self.lang, error), true))
                .unwrap_or_default(),
            Mode::UnitConversion => {
                if matches!(
                    self.unit.conversion_result(),
                    ConversionResult::InvalidInput
                ) {
                    (t.field_number.to_owned(), true)
                } else if let Some(Err(error)) = self.unit.dcs_loop_result() {
                    let text = match error {
                        DcsLoopError::InvalidVoltage => {
                            format!("{}: {}", t.dcs_loop_voltage, t.field_number)
                        }
                        DcsLoopError::InvalidCurrent => {
                            format!("{}: {}", t.dcs_loop_current, t.field_number)
                        }
                        DcsLoopError::NonPositiveVoltage | DcsLoopError::NonPositiveCurrent => {
                            t.loop_positive_values.to_owned()
                        }
                        DcsLoopError::OutOfRange => t.loop_positive_values.to_owned(),
                    };
                    (text, true)
                } else {
                    (String::new(), false)
                }
            }
            Mode::DateCalculation => match self.date.result() {
                Some(Err(error)) => {
                    let (field, message) = match error {
                        DateError::InvalidDate(field) => (Some(field), t.invalid_date),
                        DateError::InvalidOffset(field) => {
                            (Some(field), t.field_nonnegative_integer)
                        }
                        DateError::OutOfBounds => return (t.date_out_of_bound.to_owned(), true),
                    };
                    let label = match field {
                        Some(DateField::From) => t.from,
                        Some(DateField::To) => t.to,
                        Some(DateField::Years) => t.years,
                        Some(DateField::Months) => t.months,
                        Some(DateField::Days) => t.days,
                        None => "",
                    };
                    (format!("{label}: {message}"), true)
                }
                _ => (String::new(), false),
            },
            Mode::Worksheet(_) => self
                .worksheet()
                .and_then(|session| session.display_error(self.lang))
                .map(|error| (error, true))
                .unwrap_or_default(),
            Mode::Coordinates => self
                .coordinates
                .result()
                .and_then(|result| result.as_ref().err())
                .map(|error| (i18n::coordinates::error(self.lang, error), true))
                .unwrap_or_default(),
        }
    }

    fn stats(&self) -> Option<&StatsState> {
        match self.mode {
            Mode::Statistics => Some(&self.statistics),
            mode if classic::has_sidebar(mode) => Some(&self.sidebar),
            _ => None,
        }
    }

    fn history_text(&self) -> String {
        if let Some(stats) = self.stats() {
            let from = stats.history.len().saturating_sub(metrics::HISTORY_VISIBLE);
            let mut lines = stats.history[from..].to_vec();
            if !stats.result_text.is_empty() {
                lines.push(stats.result_text.clone());
            }
            return lines.join("\n");
        }
        let items: &[String] = match self.mode {
            Mode::Standard => &self.standard.engine.history,
            Mode::Scientific => &self.scientific.engine.history,
            Mode::Programmer => &self.programmer.state.history,
            _ => &[],
        };
        items
            .iter()
            .rev()
            .take(metrics::HISTORY_VISIBLE)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn refresh(&self, ui: &AppWindow) {
        let t = self.text();
        let p = palette::resolve(self.theme, self.system_dark);
        // Keep only the outgoing extra columns for the collapse animation.
        // The five numeric columns already belong to the active standard mode.
        let previous = MODES[ui.get_mode_index() as usize];
        if self.mode == Mode::Standard && previous != self.mode {
            let columns = match previous {
                Mode::Scientific => metrics::KEYPAD_COLS,
                Mode::Programmer => metrics::KEYPAD_COLS_WIDE - metrics::KEYPAD_COLS,
                _ => 0,
            };
            let keys = self.key_model.iter().filter(|key| key.col < columns as i32);
            ui.set_outgoing_keys(ModelRc::new(VecModel::from_iter(keys)));
            if columns != 0 {
                ui.set_outgoing_fields(ModelRc::new(VecModel::from_iter(self.field_model.iter())));
            }
        }
        let mut fields = self.fields();
        ui.set_status_area(forms::arrange(self.mode, &mut fields));
        for f in &mut fields {
            if f.kind == 5 {
                f.face = presentation::face(
                    p,
                    &f.label,
                    KeyStyle::Normal,
                    true,
                    f.command == ID_CALCULATE,
                );
            }
        }
        self.field_model.set_vec(fields);
        self.refresh_keys(p);
        ui.global::<Classic>().set_menu_cut(t.menu_cut.into());
        ui.global::<Classic>().set_menu_copy(t.menu_copy.into());
        ui.global::<Classic>().set_menu_paste(t.menu_paste.into());
        ui.global::<Classic>()
            .set_menu_select_all(t.menu_select_all.into());
        ui.set_app_title(t.app_title.into());
        ui.set_mode_index(mode_index(self.mode) as i32);
        ui.set_form(classic::has_sidebar(self.mode));
        ui.set_show_history(self.show_history);
        ui.set_history_title(
            if self.stats().is_some() {
                t.running_history
            } else {
                t.menu_history
            }
            .into(),
        );
        ui.set_show_about(self.show_about);
        ui.set_show_help(self.show_help);
        ui.set_dialog_title(
            if self.show_help {
                t.help_title
            } else {
                t.about_title
            }
            .into(),
        );
        ui.set_dialog_text(
            if self.show_help {
                t.help_text
            } else {
                t.about_text
            }
            .into(),
        );
        let close = "OK";
        ui.set_close_label(close.into());
        ui.set_close_face(presentation::face(p, close, KeyStyle::Normal, true, false));
        ui.global::<Palette>().set_color_scheme(match self.theme {
            ThemeMode::System => slint::language::ColorScheme::Unknown,
            ThemeMode::White => slint::language::ColorScheme::Light,
            ThemeMode::Dark => slint::language::ColorScheme::Dark,
        });
        ui.global::<Classic>().set_p(presentation::skin(p));
        self.refresh_derived(ui);
    }

    fn refresh_keys(&self, p: &palette::Palette) {
        let (primary, secondary) = key_models(
            self.mode,
            self.text(),
            self.programmer.state.base,
            self.scientific.inv,
            p,
        );
        self.key_model.set_vec(primary);
        self.secondary_key_model.set_vec(secondary);
        self.bit_model.set_vec(if self.mode == Mode::Programmer {
            bit_cells(&self.programmer)
        } else {
            Vec::new()
        });
    }

    fn refresh_after_action(&self, ui: &AppWindow) {
        if matches!(self.mode, Mode::Scientific | Mode::Programmer) {
            self.refresh_keys(palette::resolve(self.theme, self.system_dark));
        }
        self.refresh_derived(ui);
    }

    /// Keep caret and selection intact during edits, sidebar keypresses and calculations.
    fn refresh_derived(&self, ui: &AppWindow) {
        self.refresh_result_fields();
        ui.set_expression(self.expression().into());
        let (status, error) = self.status();
        let form = classic::has_sidebar(self.mode) || self.mode == Mode::Coordinates;
        if let Some(stats) = self.stats() {
            ui.set_display(i18n::runtime_error(self.lang, &stats.display()).into());
            ui.set_display_error(stats.error.is_some());
        } else {
            ui.set_display(self.result_text().into());
            ui.set_display_error(error);
        }
        ui.set_binary(self.mode == Mode::Programmer && self.programmer.state.base == 2);
        ui.set_status_text(if form && self.mode != Mode::UnitConversion {
            status.into()
        } else {
            SharedString::default()
        });
        ui.set_history_text(self.history_text().into());
        ui.set_history_footer(if self.mode == Mode::Statistics {
            format!("{} = {}", self.text().count, self.statistics.count()).into()
        } else {
            SharedString::default()
        });
    }
}

#[cfg(windows)]
fn system_dark(_ui: &AppWindow) -> bool {
    crate::appearance::system_prefers_dark()
}

#[cfg(not(windows))]
fn system_dark(ui: &AppWindow) -> bool {
    ui.global::<Palette>().get_color_scheme() == slint::language::ColorScheme::Dark
}

pub fn run(options: LaunchOptions) -> Result<(), Box<dyn std::error::Error>> {
    let ui = AppWindow::new()?;
    let state = Rc::new(RefCell::new(AppState::new(&options)));
    ui.global::<Classic>().set_s(presentation::sizes());
    presentation::layout(&ui, options.mode, options.lang, 1.);
    {
        let mut state = state.borrow_mut();
        state.system_dark = system_dark(&ui);
        ui.set_fields(ModelRc::from(state.field_model.clone()));
        ui.set_keys(ModelRc::from(state.key_model.clone()));
        ui.set_secondary_keys(ModelRc::from(state.secondary_key_model.clone()));
        ui.set_bit_keys(ModelRc::from(state.bit_model.clone()));
        state.refresh(&ui);
    }
    menu::connect(&ui, &state);

    let weak = ui.as_weak();
    let state_for_text = state.clone();
    ui.on_request_field_text(move |id, value| {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        let mut state = state_for_text.borrow_mut();
        state.set_field_text(id, value.to_string());
        state.refresh_derived(&ui);
    });

    let weak = ui.as_weak();
    let state_for_selection = state.clone();
    ui.on_request_field_selection(move |id, index| {
        if let Some(ui) = weak.upgrade() {
            let mut state = state_for_selection.borrow_mut();
            state.set_selection(id, index);
            state.refresh(&ui);
        }
    });

    let weak = ui.as_weak();
    let state_for_action = state.clone();
    ui.on_request_action(move |command| {
        if let Some(ui) = weak.upgrade() {
            let mut state = state_for_action.borrow_mut();
            state.invoke_command(command);
            if matches!(command, ID_COORD_INFO | ID_COORD_RESET) {
                state.refresh(&ui);
            } else {
                state.refresh_after_action(&ui);
            }
        }
    });

    let screenshot_result = Rc::new(RefCell::new(None));
    let screenshot_requested = options.screenshot.is_some();
    let on_ready = options.screenshot.map(|path| {
        let weak = ui.as_weak();
        let capture = screenshot_result.clone();
        Box::new(move || {
            let result = weak
                .upgrade()
                .ok_or_else(|| "Slint window closed before screenshot".to_owned())
                .and_then(|ui| {
                    let pixels = ui
                        .window()
                        .take_snapshot()
                        .map_err(|error| error.to_string())?;
                    let mut bgra = Vec::with_capacity(pixels.as_bytes().len());
                    for pixel in pixels.as_slice() {
                        bgra.extend_from_slice(&[pixel.b, pixel.g, pixel.r, pixel.a]);
                    }
                    crate::png::write_bgra(&path, pixels.width(), pixels.height(), &bgra)
                        .map_err(|error| error.to_string())
                });
            *capture.borrow_mut() = Some(result);
            let _ = slint::quit_event_loop();
        }) as Box<dyn FnOnce()>
    });
    crate::viewport::install(
        &ui,
        move |ui, changed| {
            if changed {
                let mut state = state.borrow_mut();
                if state.theme == ThemeMode::System {
                    state.system_dark = system_dark(ui);
                    state.refresh(ui);
                }
            }
            let state = state.borrow();
            (state.mode, state.lang, state.theme)
        },
        on_ready,
    );
    if screenshot_requested {
        slint::Timer::single_shot(Duration::from_secs(10), || {
            let _ = slint::quit_event_loop();
        });
    }

    ui.run()?;
    if screenshot_requested {
        match screenshot_result.borrow_mut().take() {
            Some(result) => result?,
            None => return Err("Slint event loop closed before the screenshot was captured".into()),
        }
    }
    Ok(())
}

fn unit_value_field(id: i32) -> Option<UnitField> {
    match id {
        ID_UNIT_VALUE => Some(UnitField::Value),
        ID_UNIT_RESULT => Some(UnitField::ConvertedValue),
        _ => None,
    }
}

fn field(
    id: i32,
    label: impl Into<SharedString>,
    value: impl Into<SharedString>,
    kind: i32,
    options: Vec<String>,
    selected: usize,
    command: i32,
) -> FieldSpec {
    FieldSpec {
        id,
        label: label.into(),
        value: value.into(),
        kind,
        options: string_model(options),
        selected: selected as i32,
        command,
        ..Default::default()
    }
}

fn selection<T: PartialEq>(id: i32, label: &str, options: &[(T, &str)], current: T) -> FieldSpec {
    field(
        id,
        label,
        "",
        1,
        options.iter().map(|(_, label)| label.to_string()).collect(),
        options
            .iter()
            .position(|(value, _)| *value == current)
            .unwrap_or(0),
        -1,
    )
}

fn string_model<S: AsRef<str>>(items: impl IntoIterator<Item = S>) -> ModelRc<SharedString> {
    let items = items
        .into_iter()
        .map(|item| SharedString::from(item.as_ref()))
        .collect::<Vec<_>>();
    if items.is_empty() {
        ModelRc::default()
    } else {
        ModelRc::new(VecModel::from(items))
    }
}

fn primary_key_specs(mode: Mode, text: &Text) -> Vec<KeySpec> {
    match mode {
        Mode::Standard => actions::standard_keys(),
        Mode::Scientific => actions::scientific_keys(),
        Mode::Programmer => actions::programmer_keys(),
        Mode::Statistics | Mode::UnitConversion | Mode::DateCalculation | Mode::Worksheet(_) => {
            actions::stats_keys(text.stats_add)
        }
        _ => Vec::new(),
    }
}

fn secondary_key_specs(mode: Mode, _text: &Text) -> Vec<KeySpec> {
    if mode == Mode::Scientific {
        actions::standard_keys()
    } else {
        Vec::new()
    }
}

fn key_models(
    mode: Mode,
    text: &Text,
    base: u8,
    inverse: bool,
    p: &palette::Palette,
) -> (Vec<KeyCell>, Vec<KeyCell>) {
    let (cols, rows) = match mode {
        Mode::Programmer => (metrics::KEYPAD_COLS_WIDE, metrics::KEYPAD_ROWS),
        Mode::Scientific => (metrics::KEYPAD_COLS, metrics::SCIENTIFIC_ROWS),
        _ => (metrics::KEYPAD_COLS, metrics::KEYPAD_ROWS),
    };
    let mut primary = primary_key_specs(mode, text);
    if mode == Mode::Programmer {
        for spec in &mut primary {
            spec.enabled = classic::programmer_key_enabled(spec, base);
        }
    }
    let secondary = secondary_key_specs(mode, text);
    (
        key_cells(&primary, cols, rows, ID_PRIMARY_KEY_BASE, inverse, p),
        key_cells(
            &secondary,
            metrics::KEYPAD_COLS,
            metrics::KEYPAD_ROWS,
            ID_SECONDARY_KEY_BASE,
            false,
            p,
        ),
    )
}

fn key_cells(
    specs: &[KeySpec],
    columns: usize,
    rows: usize,
    base: i32,
    inverse: bool,
    p: &palette::Palette,
) -> Vec<KeyCell> {
    specs
        .iter()
        .zip(classic::key_placements(specs, columns, rows))
        .enumerate()
        .map(|(index, (spec, slot))| KeyCell {
            label: spec.label.into(),
            command: base + index as i32,
            row: slot.row as i32,
            col: slot.col as i32,
            row_span: spec.span_y as i32,
            col_span: spec.span_x as i32,
            enabled: spec.enabled,
            blank: spec.style == KeyStyle::Blank,
            active: inverse && matches!(spec.action, Action::Inv),
            face: presentation::face(p, spec.label, spec.style, spec.enabled, false),
        })
        .collect()
}

fn bit_cells(programmer: &ProgrammerSession) -> Vec<KeyCell> {
    let state = &programmer.state;
    (0..64)
        .map(|slot| {
            let row = slot / 32;
            let col = slot % 32;
            let bit = if row == 0 { 63 - col } else { 31 - col };
            let enabled = bit < state.word as usize;
            let set = enabled && state.value & (1u64 << bit) != 0;
            KeyCell {
                label: SharedString::from(if set { "1" } else { "0" }),
                command: ID_BIT_KEY_BASE + bit as i32,
                row: row as i32,
                col: col as i32,
                row_span: 1,
                col_span: 1,
                enabled,
                active: set,
                ..Default::default()
            }
        })
        .collect()
}

fn today() -> Date {
    crate::date::local_date()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustic_calc_app::units::CategoryId;

    fn state() -> AppState {
        let options = LaunchOptions {
            mode: Mode::Standard,
            lang: Lang::En,
            theme: ThemeMode::White,
            screenshot: None,
        };
        AppState::with_today(&options, Date::new(2024, 2, 29).unwrap())
    }

    #[test]
    fn all_eleven_modes_have_live_frontend_content() {
        let mut state = state();
        for (index, mode) in MODES.iter().copied().enumerate() {
            state.set_mode_index(index as i32);
            assert_eq!(state.mode, mode);
            let has_controls =
                !state.fields().is_empty() || !primary_key_specs(mode, state.text()).is_empty();
            assert!(has_controls, "missing Slint controls for {mode:?}");
            assert!(!state.status().0.contains("not connected"));
        }
    }

    #[test]
    fn keypad_selectors_retain_the_selected_angle_base_and_word() {
        let mut state = state();
        for lang in [Lang::Ru, Lang::En] {
            state.lang = lang;
            state.mode = Mode::Scientific;
            state.set_selection(ID_ANGLE, 1);
            let fields = state.fields();
            assert_eq!(fields.len(), 1);
            assert_eq!(fields[0].label.as_str(), i18n::category(lang, "Angle"));
            assert_eq!(fields[0].selected, 1);

            state.mode = Mode::Programmer;
            state.set_selection(ID_PROG_BASE, 0);
            state.set_selection(ID_PROG_WORD, 3);
            let fields = state.fields();
            assert_eq!(fields.len(), 2);
            assert_eq!((fields[0].id, fields[0].selected), (ID_PROG_BASE, 0));
            assert_eq!((fields[1].id, fields[1].selected), (ID_PROG_WORD, 3));
        }
    }

    #[test]
    fn standard_key_faces_and_spans_follow_the_shared_contract() {
        let state = state();
        for skin in [&palette::LIGHT, &palette::WHITE, &palette::DARK] {
            let (keys, right) = key_models(Mode::Standard, state.text(), 10, false, skin);
            assert!(right.is_empty());
            let find = |name: &str| keys.iter().find(|k| k.label == name).unwrap();
            assert_eq!((find("0").row, find("0").col_span), (5, 2));
            assert_eq!((find(".").row, find(".").col), (5, 2));
            assert_eq!((find("=").col, find("=").row_span), (4, 2));
            for (name, style) in [
                ("MC", KeyStyle::Memory),
                ("0", KeyStyle::Normal),
                ("=", KeyStyle::Equals),
            ] {
                assert_eq!(
                    find(name).face,
                    presentation::face(skin, name, style, true, false)
                );
            }
        }
    }

    #[test]
    fn form_modes_share_a_sidebar_but_statistics_has_its_own_session() {
        let mut state = state();
        state.mode = Mode::UnitConversion;
        let keys = primary_key_specs(state.mode, state.text());
        let index = keys.iter().position(|k| k.label == "7").unwrap();
        state.invoke_command(ID_PRIMARY_KEY_BASE + index as i32);
        for mode in MODES.into_iter().filter(|&m| classic::has_sidebar(m)) {
            state.set_mode_index(mode_index(mode) as i32);
            assert_eq!(state.stats().unwrap().display(), "7");
            assert_eq!(primary_key_specs(mode, state.text()).len(), keys.len());
        }
        state.mode = Mode::Statistics;
        assert_eq!(state.stats().unwrap().display(), "0");
        assert!(primary_key_specs(Mode::Coordinates, state.text()).is_empty());
    }

    #[test]
    fn all_forms_fit_the_client_without_overlapping_siblings() {
        let mut state = state();
        for mode in MODES {
            if !classic::has_sidebar(mode) && mode != Mode::Coordinates {
                continue;
            }
            state.mode = mode;
            for extra in [false, true] {
                if extra {
                    state.date.set_mode(DateMode::Shift);
                    state.unit.select_category(CategoryId::DcsSignals).unwrap();
                }
                state.show_coordinate_help = extra;
                let mut fields = state.fields();
                let status = forms::arrange(mode, &mut fields);
                let (w, h) = classic::mode_client_size(mode, 0);
                let boxes = fields
                    .iter()
                    .filter(|f| !f.panel)
                    .flat_map(|f| [&f.bounds, &f.caption])
                    .chain([&status])
                    .filter(|r| r.w > 0.)
                    .collect::<Vec<_>>();
                for (i, b) in boxes.iter().enumerate() {
                    let x = if classic::has_sidebar(mode) {
                        2. * metrics::MARGIN + metrics::SIDEBAR_W
                    } else {
                        metrics::MARGIN
                    };
                    assert!(b.left >= x && b.top >= metrics::MARGIN, "{mode:?} {b:?}");
                    assert!(
                        b.h > 0.
                            && b.left + b.w <= w as f32 - metrics::MARGIN
                            && b.top + b.h <= h as f32 - metrics::MARGIN,
                        "{mode:?} {b:?}"
                    );
                    for other in &boxes[..i] {
                        assert!(
                            b.left + b.w <= other.left
                                || other.left + other.w <= b.left
                                || b.top + b.h <= other.top
                                || other.top + other.h <= b.top,
                            "{mode:?} {b:?} {other:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn arithmetic_and_programmer_key_models_dispatch_to_shared_sessions() {
        fn click(state: &mut AppState, specs: &[KeySpec], base: i32, label: &str) {
            let index = specs
                .iter()
                .position(|spec| spec.label == label)
                .unwrap_or_else(|| panic!("missing keypad key {label}"));
            state.invoke_command(base + index as i32);
        }

        let mut state = state();
        let standard = actions::standard_keys();
        for label in ["7", "+", "3", "="] {
            click(&mut state, &standard, ID_PRIMARY_KEY_BASE, label);
        }
        assert_eq!(state.result_text(), "10");

        state.mode = Mode::Programmer;
        state.set_selection(ID_PROG_BASE, 0);
        let programmer = actions::programmer_keys();
        click(&mut state, &programmer, ID_PRIMARY_KEY_BASE, "F");
        assert_eq!(state.result_text(), "F");
        assert_eq!(bit_cells(&state.programmer).len(), 64);

        state.mode = Mode::Scientific;
        let standard = actions::standard_keys();
        for label in ["7", "+", "3", "="] {
            click(&mut state, &standard, ID_SECONDARY_KEY_BASE, label);
        }
        assert_eq!(state.result_text(), "10");

        state.mode = Mode::Statistics;
        let stats_add_label = state.text().stats_add;
        let stats = actions::stats_keys(stats_add_label);
        click(&mut state, &stats, ID_PRIMARY_KEY_BASE, "5");
        click(&mut state, &stats, ID_PRIMARY_KEY_BASE, &stats_add_label);
        assert_eq!(state.statistics.data, vec![5.0]);
    }

    #[test]
    fn shared_date_worksheet_unit_and_coordinate_sessions_are_wired() {
        let mut state = state();
        state.mode = Mode::DateCalculation;
        state.set_field_text(ID_TO, "07.03.2024".into());
        state.calculate();
        assert_eq!(state.result_text(), "7 days");

        state.mode = Mode::Worksheet(WorksheetKind::FuelMpg);
        state.set_selection(ID_WORKSHEET_TARGET, 2);
        state.set_field_text(ID_WORKSHEET_FIELD_BASE, "300".into());
        state.set_field_text(ID_WORKSHEET_FIELD_BASE + 1, "10".into());
        state.calculate();
        assert_eq!(state.result_text(), "30");

        state.mode = Mode::UnitConversion;
        state.set_selection(
            ID_UNIT_CATEGORY,
            state
                .unit
                .categories()
                .iter()
                .position(|category| category.id == CategoryId::Temperature)
                .unwrap() as i32,
        );
        assert!(!state
            .fields()
            .iter()
            .any(|field| field.kind == 2 && field.label == "В"));
        state.set_selection(ID_UNIT_FROM, 1);
        state.set_selection(ID_UNIT_TO, 0);
        state.set_field_text(ID_UNIT_VALUE, "32".into());
        assert_eq!(state.unit_result(), "0");

        state.mode = Mode::Coordinates;
        state.set_field_text(ID_COORD_LATITUDE, "55.7558".into());
        state.set_field_text(ID_COORD_LONGITUDE, "37.6173".into());
        state.set_field_text(ID_COORD_HEIGHT, "150".into());
        state.calculate();
        assert!(state.coordinates.result().is_some_and(Result::is_ok));
    }

    #[test]
    fn unit_editors_recompute_in_both_directions_without_losing_raw_input() {
        let mut state = state();
        state.mode = Mode::UnitConversion;
        state.unit.select_category(CategoryId::Temperature).unwrap();
        state.set_selection(ID_UNIT_FROM, 1);
        state.set_selection(ID_UNIT_TO, 0);
        state.field_model.set_vec(state.fields());
        let read = |state: &AppState, id| state.field_model.iter().find(|f| f.id == id).unwrap();
        state.set_field_text(ID_UNIT_VALUE, "32".into());
        state.refresh_result_fields();
        assert_eq!(read(&state, ID_UNIT_RESULT).value, "0");
        assert_eq!(read(&state, ID_UNIT_RESULT).kind, 0);
        state.set_field_text(ID_UNIT_RESULT, "100,0".into());
        state.refresh_result_fields();
        assert_eq!(read(&state, ID_UNIT_VALUE).value, "212");
        assert_eq!(read(&state, ID_UNIT_RESULT).value, "100,0");
        state.set_field_text(ID_UNIT_RESULT, "-".into());
        state.refresh_result_fields();
        assert_eq!(read(&state, ID_UNIT_VALUE).value, "");
        assert!(read(&state, ID_UNIT_VALUE)
            .label
            .contains(state.text().error_invalid_input));
        assert_eq!(read(&state, ID_UNIT_RESULT).value, "-");
    }

    #[test]
    fn date_mode_and_language_updates_keep_shared_drafts() {
        let mut state = state();
        state.mode = Mode::DateCalculation;
        state.set_field_text(ID_TO, "15.03.2024".into());
        state.set_selection(ID_DATE_MODE, 1);
        state.set_selection(ID_DATE_MODE, 0);
        assert_eq!(state.date.text(DateField::To), "15.03.2024");
        state.lang = Lang::Ru;
        assert!(state.fields().iter().any(|field| field.label == "В"));
    }

    #[test]
    fn derived_edits_preserve_editor_values_and_dropdown_models() {
        for lang in [Lang::Ru, Lang::En] {
            let mut state = state();
            state.lang = lang;
            state.mode = Mode::Coordinates;
            state.set_field_text(ID_COORD_LATITUDE, "55.7558".into());
            state.set_field_text(ID_COORD_LONGITUDE, "37.6173".into());
            state.calculate();
            let before = state.fields();
            assert!(!before
                .iter()
                .find(|field| field.id == ID_COORD_NORTHING)
                .unwrap()
                .value
                .is_empty());
            state.field_model.set_vec(before.clone());

            state.set_field_text(ID_COORD_LATITUDE, "55,".into());
            let definition = format!("{} +x_0=1", state.coordinates.definition());
            state.set_field_text(ID_COORD_DEFINITION, definition.clone());
            state.refresh_result_fields();
            let expected = state.fields();
            for (row, old) in before.iter().enumerate() {
                let current = state.field_model.row_data(row).unwrap();
                assert_eq!(current.id, old.id);
                assert_eq!(current.label, old.label);
                assert_eq!(current.options, old.options);
                if current.kind == 2 {
                    assert_eq!(current.value, expected[row].value);
                } else {
                    // The editor owns its current text/caret. A derived refresh
                    // must not write a replacement editor row into the model.
                    assert_eq!(current.value, old.value);
                }
            }
            assert_eq!(
                state.coordinates.text(CoordinateInputField::Latitude),
                "55,"
            );
            assert_eq!(state.coordinates.definition(), definition);
            let northing = (0..state.field_model.row_count())
                .filter_map(|row| state.field_model.row_data(row))
                .find(|field| field.id == ID_COORD_NORTHING)
                .unwrap();
            assert!(northing.value.is_empty());
            let source = (0..state.field_model.row_count())
                .filter_map(|row| state.field_model.row_data(row))
                .find(|field| field.id == ID_COORD_SOURCE)
                .unwrap();
            assert!(source
                .value
                .contains(i18n::coordinates::text(lang).modified));
        }
    }

    #[test]
    fn derived_results_match_full_refresh_after_valid_and_invalid_edits() {
        for lang in [Lang::Ru, Lang::En] {
            for (mode, input, valid) in [
                (Mode::UnitConversion, ID_LOOP_VOLTAGE, "12"),
                (Mode::DateCalculation, ID_TO, "07.03.2024"),
                (
                    Mode::Worksheet(WorksheetKind::Mortgage),
                    ID_WORKSHEET_FIELD_BASE,
                    "200000",
                ),
                (
                    Mode::Worksheet(WorksheetKind::VehicleLease),
                    ID_WORKSHEET_FIELD_BASE,
                    "20000",
                ),
                (
                    Mode::Worksheet(WorksheetKind::FuelMpg),
                    ID_WORKSHEET_FIELD_BASE,
                    "300",
                ),
                (
                    Mode::Worksheet(WorksheetKind::FuelL100),
                    ID_WORKSHEET_FIELD_BASE,
                    "300",
                ),
            ] {
                let mut state = state();
                state.lang = lang;
                state.mode = mode;
                if mode == Mode::UnitConversion {
                    state.unit.select_category(CategoryId::DcsSignals).unwrap();
                }
                state.field_model.set_vec(state.fields());
                for value in [valid, "invalid", ""] {
                    state.set_field_text(input, value.into());
                    state.calculate();
                    state.refresh_result_fields();
                    for (row, expected) in state.fields().iter().enumerate() {
                        if expected.kind == 2 {
                            assert_eq!(
                                state.field_model.row_data(row).unwrap().value,
                                expected.value,
                                "{mode:?}, {lang:?}, input={value:?}, field={}",
                                expected.id
                            );
                        }
                    }
                }
            }
        }
    }
}
