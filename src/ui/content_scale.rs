//! Shared calculator zoom. Leave the system DPI alone for frames and OS metrics.
//! Above 100%, doubling the monitor scale grows the content by about 26%.
pub fn physical_scale(monitor_scale: f32) -> f32 {
    if !monitor_scale.is_finite() || monitor_scale <= 0.0 {
        1.0
    } else if monitor_scale > 1.0 {
        monitor_scale.cbrt()
    } else {
        monitor_scale
    }
}

/// Toolkits already multiply logical lengths by the monitor scale. Compensate
/// once so the resulting physical size matches the pixel-based Win32 edition.
#[allow(dead_code)] // Only used by the toolkit editions.
pub fn logical_scale(monitor_scale: f32) -> f32 {
    if monitor_scale.is_finite() && monitor_scale > 1.0 {
        physical_scale(monitor_scale) / monitor_scale
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolkit_and_native_pixels_match_on_the_full_dpi_matrix() {
        let mut previous = 0.0;
        for (dpi, expected) in [
            (72, 230),
            (96, 307),
            (120, 331),
            (144, 351),
            (168, 370),
            (192, 387),
            (240, 417),
            (288, 443),
            (384, 487),
        ] {
            let monitor = dpi as f32 / 96.0;
            let factor = physical_scale(monitor);
            assert!(factor > previous && factor <= monitor);
            assert_eq!((307.0 * factor).round() as i32, expected);
            assert!((monitor * logical_scale(monitor) - factor).abs() < 1e-6);
            previous = factor;
        }
    }

    #[test]
    fn missing_or_invalid_monitor_data_uses_the_base_size() {
        for monitor in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert_eq!(logical_scale(monitor), 1.0);
            assert_eq!(physical_scale(monitor), 1.0);
        }
    }
}
