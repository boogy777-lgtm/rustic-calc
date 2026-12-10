//! Temporary UTF-16 for length-delimited native drawing calls.

const INLINE_UNITS: usize = 128;

/// Keep ordinary labels on the stack, with an unbounded fallback for user text.
/// The slice is valid only for the duration of the callback.
pub(crate) fn with_utf16<R>(text: &str, use_text: impl FnOnce(&[u16]) -> R) -> R {
    let mut inline = [0; INLINE_UNITS];
    let mut len = 0;
    let mut encoded = text.encode_utf16();
    while let Some(unit) = encoded.next() {
        if len == inline.len() {
            // UTF-8 byte length bounds the number of UTF-16 code units, so
            // copying the prefix and encoding the remainder cannot reallocate.
            let mut wide = Vec::with_capacity(text.len());
            wide.extend_from_slice(&inline);
            wide.push(unit);
            wide.extend(encoded);
            return use_text(&wide);
        }
        inline[len] = unit;
        len += 1;
    }
    use_text(&inline[..len])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_labels_and_length_delimited_nuls() {
        for text in ["", "0123456789", "Вычислить", "x² √ π", "A\0B", "😀"] {
            with_utf16(text, |wide| {
                assert_eq!(wide, text.encode_utf16().collect::<Vec<_>>());
            });
        }
    }

    #[test]
    fn preserves_long_text_and_surrogate_pairs_at_the_inline_boundary() {
        for prefix in [
            INLINE_UNITS - 2,
            INLINE_UNITS - 1,
            INLINE_UNITS,
            INLINE_UNITS + 1,
        ] {
            for suffix in ["", "x", "😀", "😀 Привет"] {
                let text = "a".repeat(prefix) + suffix;
                with_utf16(&text, |wide| {
                    assert_eq!(wide, text.encode_utf16().collect::<Vec<_>>());
                    assert_eq!(String::from_utf16(wide).unwrap(), text);
                });
            }
        }
    }
}
