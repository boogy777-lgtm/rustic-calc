//! Coordinate captions and clipboard output follow the Win32 form.
use super::Lang;
use rustic_calc_app::coordinate_session::CoordinateSession;
use rustic_calc_app::coordinate_session::CoordinateTemplate;
use rustic_calc_app::coordinate_session::CoordinateTemplateSelection;
use rustic_calc_app::coordinates::catalogue;
use rustic_calc_app::i18n::coordinates;

pub fn value(metres: f64) -> String {
    format!("{metres:.3}")
}

pub fn copy(session: &CoordinateSession, lang: Lang) -> String {
    let Some(Ok(point)) = session.result() else {
        return String::new();
    };
    let t = coordinates::text(lang);
    format!(
        "{}: {:.3}\r\n{}: {:.3}",
        t.northing, point.northing_m, t.easting, point.easting_m
    )
}

pub fn source(session: &CoordinateSession, templates: &[CoordinateTemplate], lang: Lang) -> String {
    let t = coordinates::text(lang);
    if let CoordinateTemplateSelection::Template(id) = session.selection() {
        if let Some(template) = templates.iter().find(|item| item.id == *id) {
            let status = if session.definition().trim() == template.definition {
                t.original
            } else {
                t.modified
            };
            return format!("{}: geo-ts/msk · {} · {status}", t.source, id.as_str());
        }
    }
    if templates.is_empty() && session.definition().is_empty() {
        t.no_templates.into()
    } else {
        t.custom_status.into()
    }
}

/// The localized help already ends in the translated source prefix.
pub fn help(lang: Lang) -> String {
    let t = coordinates::text(lang);
    format!(
        "{}{}\n{}: {}\n\n{}",
        t.help.replace("\r\n", "\n"),
        catalogue::SOURCE,
        t.revision,
        catalogue::REVISION,
        catalogue::LICENSE
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustic_calc_app::coordinate_session::CoordinateInputField;

    #[test]
    fn keep_source_status_help_and_three_decimal_coordinates_identical() {
        let mut session = CoordinateSession::new();
        let templates = session.templates();
        for lang in [Lang::Ru, Lang::En] {
            let t = coordinates::text(lang);
            let note = source(&session, &templates, lang);
            assert!(note.contains("geo-ts/msk"));
            assert!(note.ends_with(t.original));
            let full = help(lang);
            assert_eq!(full.matches(catalogue::SOURCE).count(), 1);
            assert!(full.ends_with(catalogue::LICENSE));
        }
        session.set_text(CoordinateInputField::Latitude, "55.7558");
        session.set_text(CoordinateInputField::Longitude, "37.6173");
        let p = session.calculate().unwrap();
        let t = coordinates::text(Lang::Ru);
        let expected = format!(
            "{}: {}\r\n{}: {}",
            t.northing,
            value(p.northing_m),
            t.easting,
            value(p.easting_m)
        );
        assert_eq!(copy(&session, Lang::Ru), expected);
        session.set_definition("modified");
        assert!(source(&session, &templates, Lang::Ru).ends_with(t.modified));
        assert!(copy(&session, Lang::Ru).is_empty());
    }
}
