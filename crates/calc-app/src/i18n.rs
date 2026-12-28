//! Interface strings and display-name translations.

pub mod coordinates;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Ru,
    En,
}

impl Default for Lang {
    fn default() -> Self {
        Self::Ru
    }
}

macro_rules! calculator_help {
    (Ru) => {
        "Калькулятор\n\nЦифры и операторы; Enter или = — вычисление, Backspace — удаление, Esc — очистка.\nCtrl+1..4: обычный, инженерный, программист, статистика.\nCtrl+5/6: единицы и даты; Ctrl+7/8: ипотека и аренда; Ctrl+9/0: расход топлива.\nCtrl+U и Ctrl+E — альтернативные сочетания для единиц и дат.\nCtrl+G: WGS84 → МСК; F2 в этом режиме: параметры, ограничения, источники и лицензия.\nВ формах Tab перемещает фокус; в датах, таблицах и координатах Enter запускает вычисление.\nВ конвертере единиц редактируйте любое числовое поле; второе пересчитывается автоматически."
    };
    (En) => {
        "Calculator\n\nDigits and operators; Enter or = evaluates, Backspace deletes, Esc clears.\nCtrl+1..4: standard, scientific, programmer, statistics.\nCtrl+5/6: units and dates; Ctrl+7/8: mortgage and lease; Ctrl+9/0: fuel economy.\nCtrl+U and Ctrl+E also open units and dates.\nCtrl+G: WGS84 → MSK; F2 in that mode shows parameters, limits, sources and license.\nTab moves focus; Enter calculates in dates, worksheets and coordinates.\nIn unit conversion, edit either numeric field; the other is calculated immediately."
    };
}

impl Lang {
    pub fn blood_rune_help(self) -> &'static str {
        match self {
            Self::Ru => concat!(calculator_help!(Ru), "\nЭкспериментальная сборка Blood + Rune. Храните EXE и rustic_blood.dll в одной папке."),
            Self::En => concat!(calculator_help!(En), "\nExperimental Blood + Rune build. Keep the EXE and rustic_blood.dll together."),
        }
    }

    pub fn blood_rune_title(self) -> &'static str {
        match self {
            Self::Ru => "Rustic Calc · Blood + Rune (эксперимент)",
            Self::En => "Rustic Calc · Blood + Rune (experimental)",
        }
    }

    pub fn text(self) -> &'static Text {
        match self {
            Self::Ru => &RU,
            Self::En => &EN,
        }
    }
}

#[cfg(test)]
mod branding_tests {
    use super::Lang;
    #[test]
    fn about_tracks_package_metadata_in_both_locales() {
        for lang in [Lang::Ru, Lang::En] {
            let text = lang.text();
            assert_eq!(text.app_title, "Rustic Calc");
            assert!(text.about_text.contains(env!("CARGO_PKG_VERSION")));
            assert!(text.about_text.contains(env!("CARGO_PKG_LICENSE")));
            assert!(text.about_text.contains(env!("CARGO_PKG_REPOSITORY")));
        }
    }
}

pub struct Text {
    pub app_title: &'static str,
    pub menu_view: &'static str,
    pub menu_edit: &'static str,
    pub menu_help: &'static str,
    pub menu_language: &'static str,
    pub menu_theme: &'static str,
    pub menu_standard: &'static str,
    pub menu_scientific: &'static str,
    pub menu_programmer: &'static str,
    pub menu_statistics: &'static str,
    pub menu_unit: &'static str,
    pub menu_date: &'static str,
    pub menu_coordinates: &'static str,
    pub menu_worksheets: &'static str,
    pub menu_mortgage: &'static str,
    pub menu_lease: &'static str,
    pub menu_mpg: &'static str,
    pub menu_l100: &'static str,
    pub menu_history: &'static str,
    pub menu_grouping: &'static str,
    pub menu_cut: &'static str,
    pub menu_select_all: &'static str,
    pub menu_copy: &'static str,
    pub menu_paste: &'static str,
    pub menu_help_item: &'static str,
    pub menu_about: &'static str,
    pub menu_updates: &'static str,
    pub help_title: &'static str,
    pub help_text: &'static str,
    pub about_title: &'static str,
    pub about_text: &'static str,
    pub lang_russian: &'static str,
    pub lang_english: &'static str,
    pub theme_system: &'static str,
    pub theme_white: &'static str,
    pub theme_dark: &'static str,
    pub angle_degrees: &'static str,
    pub angle_radians: &'static str,
    pub angle_grads: &'static str,
    pub base: &'static str,
    pub word_size: &'static str,
    pub hex: &'static str,
    pub dec: &'static str,
    pub oct: &'static str,
    pub bin: &'static str,
    pub qword: &'static str,
    pub dword: &'static str,
    pub word: &'static str,
    pub byte: &'static str,
    pub unit_title: &'static str,
    pub from: &'static str,
    pub to: &'static str,
    pub dcs_loop_title: &'static str,
    pub dcs_loop_voltage: &'static str,
    pub dcs_loop_current: &'static str,
    pub date_title: &'static str,
    pub date_diff_mode: &'static str,
    pub date_shift_mode: &'static str,
    pub operation: &'static str,
    pub years: &'static str,
    pub months: &'static str,
    pub days: &'static str,
    pub add: &'static str,
    pub subtract: &'static str,
    pub diff_ymwd: &'static str,
    pub diff_days: &'static str,
    pub result_date: &'static str,
    pub calculate: &'static str,
    pub days_suffix: &'static str,
    pub invalid_date: &'static str,
    pub date_out_of_bound: &'static str,
    pub worksheet_title: &'static str,
    pub running_history: &'static str,
    pub count: &'static str,
    pub stats_average: &'static str,
    pub stats_average_squares: &'static str,
    pub stats_sum: &'static str,
    pub stats_sum_squares: &'static str,
    pub stats_sd: &'static str,
    pub stats_sd_sample: &'static str,
    pub stats_add: &'static str,
    pub error_invalid_input: &'static str,
    pub error_undefined: &'static str,
    pub error_divide_zero: &'static str,
    pub error_overflow: &'static str,
    pub error_unable: &'static str,
    pub field_required: &'static str,
    pub field_number: &'static str,
    pub field_nonnegative_integer: &'static str,
    pub loop_positive_values: &'static str,
}

pub static RU: Text = Text {
    app_title: "Rustic Calc",
    menu_view: "Вид",
    menu_edit: "Правка",
    menu_help: "Справка",
    menu_language: "Язык",
    menu_theme: "Тема",
    menu_standard: "Обычный",
    menu_scientific: "Инженерный",
    menu_programmer: "Программист",
    menu_statistics: "Статистика",
    menu_unit: "Преобразование единиц",
    menu_date: "Вычисление даты",
    menu_coordinates: "WGS84 → МСК",
    menu_worksheets: "Рабочие таблицы",
    menu_mortgage: "Ипотека",
    menu_lease: "Аренда автомобиля",
    menu_mpg: "Расход топлива (mpg)",
    menu_l100: "Расход топлива (л/100 км)",
    menu_history: "Журнал",
    menu_grouping: "Группировка разрядов",
    menu_cut: "Вырезать",
    menu_select_all: "Выделить всё",
    menu_copy: "Копировать",
    menu_paste: "Вставить",
    menu_help_item: "Справка",
    menu_about: "О программе",
    menu_updates: "Проверить обновления…",
    help_title: "Справка калькулятора",
    help_text: concat!(calculator_help!(Ru), "\nОбновления проверяются вручную в меню «Справка»."),
    about_title: "О Rustic Calc",
    about_text: concat!(
        "Rustic Calc ",
        env!("CARGO_PKG_VERSION"),
        "\n\nНативный калькулятор для Windows на Rust.\n11 режимов, RU/EN, темы и масштабирование DPI.\n\nЛицензия приложения ",
        env!("CARGO_PKG_LICENSE"),
        "\nКаталог МСК geo-ts/msk: Apache-2.0 (Ctrl+G, F2).\n",
        env!("CARGO_PKG_REPOSITORY"),
        "\n\nLinux/macOS пока не поддерживаются. PR приветствуются."
    ),
    lang_russian: "Русский",
    lang_english: "English",
    theme_system: "Системная",
    theme_white: "Светлая",
    theme_dark: "Тёмная",
    angle_degrees: "Градусы",
    angle_radians: "Радианы",
    angle_grads: "Грады",
    base: "Основание",
    word_size: "Разрядность",
    hex: "Шестн",
    dec: "Десят",
    oct: "Восьм",
    bin: "Двоичн",
    qword: "64 бита",
    dword: "32 бита",
    word: "16 бит",
    byte: "8 бит",
    unit_title: "Выберите тип единиц для преобразования",
    from: "Из",
    to: "В",
    dcs_loop_title: "Подбор сопротивления",
    dcs_loop_voltage: "Напряжение, В",
    dcs_loop_current: "Ток, мА",
    date_title: "Выберите вычисление с датой",
    date_diff_mode: "Вычислить разницу между двумя датами",
    date_shift_mode: "Прибавить или вычесть дни к указанной дате",
    operation: "Операция",
    years: "Годы",
    months: "Месяцы",
    days: "Дни",
    add: "Прибавить",
    subtract: "Вычесть",
    diff_ymwd: "Разница (годы, месяцы, недели, дни)",
    diff_days: "Разница (дни)",
    result_date: "Результат",
    calculate: "Вычислить",
    days_suffix: "дн.",
    invalid_date: "Это значение недействительно.",
    date_out_of_bound: "Дата вне допустимого диапазона",
    worksheet_title: "Выберите вычисляемое значение",
    running_history: "Журнал вычислений",
    count: "Количество",
    stats_average: "Среднее",
    stats_average_squares: "Среднее квадратов",
    stats_sum: "Сумма",
    stats_sum_squares: "Сумма квадратов",
    stats_sd: "Стандартное отклонение",
    stats_sd_sample: "Стандартное отклонение (выборка)",
    stats_add: "Доб",
    error_invalid_input: "Неверный ввод",
    error_undefined: "Результат не определён",
    error_divide_zero: "Деление на ноль невозможно",
    error_overflow: "Переполнение",
    error_unable: "Невозможно вычислить",
    field_required: "заполните поле",
    field_number: "введите число",
    field_nonnegative_integer: "введите целое число ≥ 0",
    loop_positive_values: "Напряжение и ток должны быть больше нуля",
};

pub static EN: Text = Text {
    app_title: "Rustic Calc",
    menu_view: "View",
    menu_edit: "Edit",
    menu_help: "Help",
    menu_language: "Language",
    menu_theme: "Theme",
    menu_standard: "Standard",
    menu_scientific: "Scientific",
    menu_programmer: "Programmer",
    menu_statistics: "Statistics",
    menu_unit: "Unit conversion",
    menu_date: "Date calculation",
    menu_coordinates: "WGS84 → MSK",
    menu_worksheets: "Worksheets",
    menu_mortgage: "Mortgage",
    menu_lease: "Vehicle lease",
    menu_mpg: "Fuel economy (mpg)",
    menu_l100: "Fuel economy (L/100 km)",
    menu_history: "History",
    menu_grouping: "Digit grouping",
    menu_cut: "Cut",
    menu_select_all: "Select All",
    menu_copy: "Copy",
    menu_paste: "Paste",
    menu_help_item: "View Help",
    menu_about: "About Calculator",
    menu_updates: "Check for updates…",
    help_title: "Calculator Help",
    help_text: concat!(calculator_help!(En), "\nUse Help to check for updates manually."),
    about_title: "About Rustic Calc",
    about_text: concat!(
        "Rustic Calc ",
        env!("CARGO_PKG_VERSION"),
        "\n\nA native Windows calculator built with Rust.\n11 modes, RU/EN, themes and per-monitor DPI.\n\nApplication license: ",
        env!("CARGO_PKG_LICENSE"),
        "\nMSK catalogue geo-ts/msk: Apache-2.0 (Ctrl+G, F2).\n",
        env!("CARGO_PKG_REPOSITORY"),
        "\n\nLinux/macOS are not supported yet. PRs welcome."
    ),
    lang_russian: "Russian",
    lang_english: "English",
    theme_system: "System",
    theme_white: "White",
    theme_dark: "Dark",
    angle_degrees: "Degrees",
    angle_radians: "Radians",
    angle_grads: "Grads",
    base: "Base",
    word_size: "Word size",
    hex: "Hex",
    dec: "Dec",
    oct: "Oct",
    bin: "Bin",
    qword: "Qword",
    dword: "Dword",
    word: "Word",
    byte: "Byte",
    unit_title: "Select the type of unit you want to convert",
    from: "From",
    to: "To",
    dcs_loop_title: "Loop resistor",
    dcs_loop_voltage: "Voltage, V",
    dcs_loop_current: "Current, mA",
    date_title: "Select the date calculation you want",
    date_diff_mode: "Calculate the difference between two dates",
    date_shift_mode: "Add or subtract days to a specified date",
    operation: "Operation",
    years: "Years",
    months: "Months",
    days: "Days",
    add: "Add",
    subtract: "Subtract",
    diff_ymwd: "Difference (years, months, weeks, days)",
    diff_days: "Difference (days)",
    result_date: "Result date",
    calculate: "Calculate",
    days_suffix: "days",
    invalid_date: "This value is not valid.",
    date_out_of_bound: "Date out of bound",
    worksheet_title: "Select the value you want to calculate",
    running_history: "Running History",
    count: "Count",
    stats_average: "Average",
    stats_average_squares: "Average of Squares",
    stats_sum: "Sum",
    stats_sum_squares: "Sum of Squares",
    stats_sd: "Standard Deviation",
    stats_sd_sample: "Standard Deviation Sample",
    stats_add: "Add",
    error_invalid_input: "Invalid input",
    error_undefined: "Result is undefined",
    error_divide_zero: "Cannot divide by zero",
    error_overflow: "Overflow",
    error_unable: "Unable to calculate",
    field_required: "field is required",
    field_number: "enter a number",
    field_nonnegative_integer: "enter a whole number ≥ 0",
    loop_positive_values: "Voltage and current must be positive numbers",
};

pub fn category(lang: Lang, name: &'static str) -> &'static str {
    if lang == Lang::En {
        return name;
    }
    match name {
        "Length" => "Длина",
        "Weight/Mass" => "Вес/масса",
        "Volume" => "Объём",
        "Temperature" => "Температура",
        "Angle" => "Угол",
        "Pressure" => "Давление",
        "Flow" => "Расход",
        "Mass Flow" => "Массовый расход",
        "DCS Signals" => "Сигналы DCS",
        "Force" => "Сила",
        "Torque" => "Крутящий момент",
        "Density" => "Плотность",
        "Rotational Speed" => "Частота вращения",
        "Velocity" => "Скорость",
        "Area" => "Площадь",
        "Energy" => "Энергия",
        "Power" => "Мощность",
        "Time" => "Время",
        _ => name,
    }
}

pub fn unit(lang: Lang, name: &'static str) -> &'static str {
    if lang == Lang::En {
        return name;
    }
    match name {
        "Angstrom" => "Ангстрем",
        "Nanometer" => "Нанометр",
        "Microns" => "Микроны",
        "Millimeters" => "Миллиметры",
        "Centimeters" => "Сантиметры",
        "Meter" => "Метр",
        "Kilometers" => "Километры",
        "Inch" => "Дюйм",
        "Rods" => "Роды",
        "Feet" => "Футы",
        "Yard" => "Ярд",
        "Fathom" => "Фатом",
        "Mile" => "Мили",
        "Nautical Miles" => "Морские мили",
        "PICA" => "Пика",
        "Hand" => "Хэнд",
        "Link" => "Линк",
        "Chain" => "Чейн",
        "Span" => "Спэн",
        "Milligram" => "Миллиграмм",
        "Centigram" => "Сантиграмм",
        "Decigram" => "Дециграмм",
        "Dekagram" => "Декаграмм",
        "Hectogram" => "Гектограмм",
        "Gram" => "Грамм",
        "Kilogram" => "Килограмм",
        "Tonne" => "Тонна",
        "Ounce" => "Унция",
        "Pound" => "Фунт",
        "Stone" => "Стоун",
        "Short ton" => "Короткая тонна",
        "Long ton" => "Длинная тонна",
        "Carat" => "Карат",
        "Milliliter" => "Миллилитр",
        "Cubic centimeter" => "Кубический сантиметр",
        "Liter" => "Литр",
        "Cubic meter" => "Кубический метр",
        "Barrel (oil)" => "Баррель (нефть)",
        "Cubic inch" => "Кубический дюйм",
        "Fluid ounce (UK)" => "Жидкая унция (UK)",
        "Fluid ounce (US)" => "Жидкая унция (US)",
        "Pint (US)" => "Пинта (US)",
        "Pint (UK)" => "Пинта (UK)",
        "Quart (UK)" => "Кварта (UK)",
        "Quart (US)" => "Кварта (US)",
        "Gallon (UK)" => "Галлон (UK)",
        "Gallon (US)" => "Галлон (US)",
        "Cubic feet" => "Кубические футы",
        "Cubic yard" => "Кубический ярд",
        "Degrees Celsius" => "Градусы Цельсия",
        "Degrees Fahrenheit" => "Градусы Фаренгейта",
        "Kelvin" => "Кельвин",
        "Degrees Rankine" => "Градусы Рэнкина",
        "Degree" => "Градус",
        "Gradian" => "Градиан",
        "Radian" => "Радиан",
        "Pascal" => "Паскаль",
        "Kilo Pascal" => "Килопаскаль",
        "Millimeter of mercury" => "Миллиметр ртутного столба",
        "Bar" => "Бар",
        "Atmosphere" => "Атмосфера",
        "Pound per square inch (PSI)" => "Фунт на квадратный дюйм (PSI)",
        "Mega Pascal" => "Мегапаскаль",
        "Kilogram-force per square centimeter" => "Килограмм-сила на кв. см",
        "Millimeter of water" => "Миллиметр водяного столба",
        "Inch of water" => "Дюйм водяного столба",
        "Inch of mercury" => "Дюйм ртутного столба",
        "Pound per square foot" => "Фунт на квадратный фут",
        "Millimeter per second" => "Миллиметр в секунду",
        "Centimeter per second" => "Сантиметр в секунду",
        "Miles per hour" => "Мили в час",
        "Feet per second" => "Футы в секунду",
        "Meter per second" => "Метр в секунду",
        "Meter per minute" => "Метр в минуту",
        "Feet per minute" => "Фут в минуту",
        "Kilometer per hour" => "Километр в час",
        "Knots" => "Узлы",
        "Mach (at std. atm)" => "Мах (при ст. атм.)",
        "Square millimeter" => "Квадратный миллиметр",
        "Square centimeter" => "Квадратный сантиметр",
        "Square inch" => "Квадратный дюйм",
        "Square feet" => "Квадратные футы",
        "Hectares" => "Гектары",
        "Square kilometer" => "Квадратный километр",
        "Square Yard" => "Квадратный ярд",
        "Acres" => "Акры",
        "Square mile" => "Квадратная миля",
        "Square meters" => "Квадратные метры",
        "Joule" => "Джоуль",
        "Kilojoule" => "Килоджоуль",
        "Calorie" => "Калория",
        "Kilocalorie" => "Килокалория",
        "British Thermal Unit" => "Британская тепловая единица",
        "Foot-Pound" => "Фунт-фут",
        "Electron-Volts" => "Электрон-вольты",
        "Watt-hour" => "Ватт-час",
        "Kilowatt-hour" => "Киловатт-час",
        "Megawatt-hour" => "Мегаватт-час",
        "Watt" => "Ватт",
        "Horsepower" => "Лошадиная сила",
        "Kilowatt" => "Киловатт",
        "Megawatt" => "Мегаватт",
        "BTU/minute" => "BTU/мин",
        "BTU/hour" => "BTU/час",
        "Kilocalorie/hour" => "Килокалория/час",
        "Ton of refrigeration" => "Тонна охлаждения",
        "Foot-Pound/minute" => "Фунт-фут/мин",
        "Cubic meter per second" => "Кубический метр в секунду",
        "Cubic meter per minute" => "Кубический метр в минуту",
        "Cubic meter per hour" => "Кубический метр в час",
        "Liter per second" => "Литр в секунду",
        "Liter per minute" => "Литр в минуту",
        "Liter per hour" => "Литр в час",
        "US gallon per minute (GPM)" => "Галлон США в минуту (GPM)",
        "US gallon per hour" => "Галлон США в час",
        "Cubic foot per minute (CFM)" => "Кубический фут в минуту (CFM)",
        "Cubic foot per hour" => "Кубический фут в час",
        "Barrel per day (bbl/d)" => "Баррель в сутки (bbl/d)",
        "Imperial gallon per minute" => "Имперский галлон в минуту",
        "Kilogram per second" => "Килограмм в секунду",
        "Kilogram per minute" => "Килограмм в минуту",
        "Kilogram per hour" => "Килограмм в час",
        "Tonne per hour" => "Тонна в час",
        "Tonne per day" => "Тонна в сутки",
        "Pound per second" => "Фунт в секунду",
        "Pound per minute" => "Фунт в минуту",
        "Pound per hour" => "Фунт в час",
        "Percent of span (%)" => "Процент шкалы (%)",
        "Current (4-20 mA)" => "Ток (4–20 мА)",
        "Current (0-20 mA)" => "Ток (0–20 мА)",
        "Voltage (1-5 V)" => "Напряжение (1–5 В)",
        "Voltage (2-10 V)" => "Напряжение (2–10 В)",
        "Voltage (0-10 V)" => "Напряжение (0–10 В)",
        "Pneumatic (3-15 psi)" => "Пневматика (3–15 psi)",
        "Siemens raw (0-27648)" => "Код Siemens (0–27648)",
        "Raw (0-32767)" => "Код (0–32767)",
        "Newton" => "Ньютон",
        "Kilonewton" => "Килоньютон",
        "Dekanewton" => "Деканьютон",
        "Kilogram-force" => "Килограмм-сила",
        "Pound-force" => "Фунт-сила",
        "Kip" => "Кип",
        "Newton meter" => "Ньютон-метр",
        "Kilonewton meter" => "Килоньютон-метр",
        "Kilogram-force meter" => "Килограмм-сила-метр",
        "Kilogram-force centimeter" => "Килограмм-сила-сантиметр",
        "Pound-force foot" => "Фунт-сила-фут",
        "Pound-force inch" => "Фунт-сила-дюйм",
        "Kilogram per cubic meter" => "Килограмм на кубический метр",
        "Gram per cubic centimeter" => "Грамм на кубический сантиметр",
        "Kilogram per liter" => "Килограмм на литр",
        "Pound per cubic foot" => "Фунт на кубический фут",
        "Pound per US gallon" => "Фунт на галлон США",
        "Specific gravity (water = 1)" => "Относительная плотность (вода = 1)",
        "Revolution per minute (rpm)" => "Оборот в минуту (об/мин)",
        "Revolution per second (rps)" => "Оборот в секунду (об/с)",
        "Radian per second" => "Радиан в секунду",
        "Hertz" => "Герц",
        "Microsecond" => "Микросекунда",
        "Millisecond" => "Миллисекунда",
        "Second" => "Секунда",
        "Minute" => "Минута",
        "Hour" => "Час",
        "Day" => "День",
        "Week" => "Неделя",
        _ => name,
    }
}

pub fn worksheet_arg(lang: Lang, name: &'static str) -> &'static str {
    if lang == Lang::En {
        return name;
    }
    match name {
        "Purchase price" => "Цена покупки",
        "Down payment" => "Первый взнос",
        "Term (years)" => "Срок (годы)",
        "Interest rate (%)" => "Процентная ставка (%)",
        "Monthly payment" => "Ежемесячный платёж",
        "Lease value" => "Стоимость аренды",
        "Lease period" => "Срок аренды",
        "Payments per year" => "Платежей в год",
        "Residual value" => "Остаточная стоимость",
        "Periodic payment" => "Периодический платёж",
        "Distance (miles)" => "Расстояние (мили)",
        "Fuel used (gallons)" => "Израсходовано топлива (галлоны)",
        "Fuel economy (mpg)" => "Расход топлива (mpg)",
        "Distance (kilometers)" => "Расстояние (километры)",
        "Fuel used (liters)" => "Израсходовано топлива (литры)",
        "Fuel economy (L/100 km)" => "Расход топлива (л/100 км)",
        _ => name,
    }
}

/// Maps engine error strings that reach the display.
pub fn runtime_error(lang: Lang, text: &str) -> String {
    if lang == Lang::En {
        return text.to_string();
    }
    let t = lang.text();
    let translated = match text {
        "Invalid input" => t.error_invalid_input,
        "Result is undefined" => t.error_undefined,
        "Cannot divide by zero" => t.error_divide_zero,
        "Overflow" => t.error_overflow,
        "Unable to calculate" => t.error_unable,
        "Mismatched ')'" => "Лишняя скобка",
        "Date out of bound" => t.date_out_of_bound,
        "This value is not valid." => t.invalid_date,
        "This value cannot be blank." => "Заполните поле.",
        _ => return text.to_string(),
    };
    translated.to_string()
}

fn plural_ru(value: i32, one: &'static str, few: &'static str, many: &'static str) -> &'static str {
    let n = value.unsigned_abs() % 100;
    if (11..=14).contains(&n) {
        many
    } else {
        match n % 10 {
            1 => one,
            2..=4 => few,
            _ => many,
        }
    }
}

pub fn date_parts(lang: Lang, years: i32, months: i32, weeks: i32, days: i32) -> String {
    if years == 0 && months == 0 && weeks == 0 && days == 0 {
        return match lang {
            Lang::Ru => "Даты совпадают".to_string(),
            Lang::En => "Same dates".to_string(),
        };
    }
    let mut parts = Vec::new();
    let values = [
        (years, "year", "years", ("год", "года", "лет")),
        (months, "month", "months", ("месяц", "месяца", "месяцев")),
        (weeks, "week", "weeks", ("неделя", "недели", "недель")),
        (days, "day", "days", ("день", "дня", "дней")),
    ];
    for (value, en_one, en_many, ru) in values {
        if value == 0 {
            continue;
        }
        let label = match lang {
            Lang::Ru => plural_ru(value, ru.0, ru.1, ru.2),
            Lang::En => {
                if value == 1 {
                    en_one
                } else {
                    en_many
                }
            }
        };
        parts.push(format!("{value} {label}"));
    }
    parts.join(", ")
}
