//! Native GPUI field text, caret and selection. A soft wrap never alters the
//! session draft or the UTF-8/UTF-16 offsets sent to the input method.
use super::*;

#[derive(Default)]
pub(super) struct InputLayout {
    pub(super) lines: [Option<PaintedLine>; 29],
}

/// Painting, mouse hits and IME positions must use the same scrolled origin.
pub(super) struct PaintedLine {
    line: gpui::WrappedLine,
    line_height: Pixels,
    origin: Point<Pixels>,
    scroll: Point<Pixels>,
}

impl PaintedLine {
    pub(super) fn index_at(&self, point: Point<Pixels>) -> usize {
        let local = point - self.origin;
        if local.y >= self.line.size(self.line_height).height
            && !self.line.wrap_boundaries().is_empty()
        {
            return self.line.len();
        }
        let y = local
            .y
            .max(px(0.))
            .min(self.line.size(self.line_height).height - px(0.01));
        self.line
            .closest_index_for_position(gpui::point(local.x, y), self.line_height)
            .unwrap_or_else(|i| i)
    }

    pub(super) fn vertical_index(&self, cursor: usize, down: bool) -> usize {
        let current = caret_position(&self.line, cursor, self.line_height);
        let y = if down {
            current.y + self.line_height
        } else {
            current.y - self.line_height
        };
        if y < px(0.) {
            return 0;
        }
        if y >= self.line.size(self.line_height).height {
            return self.line.len();
        }
        self.index_at(self.origin + point(current.x, y + self.line_height / 2.))
    }

    pub(super) fn range_bounds(
        &self,
        range: Range<usize>,
        field: Bounds<Pixels>,
    ) -> Bounds<Pixels> {
        let start = self.origin + caret_position(&self.line, range.start, self.line_height);
        let end = self.origin + caret_position(&self.line, range.end, self.line_height);
        let right = if start.y == end.y {
            end.x
        } else {
            field.right()
        };
        Bounds::new(start, size((right - start.x).max(px(1.)), self.line_height))
    }
}

fn caret_position(line: &gpui::WrappedLine, index: usize, height: Pixels) -> Point<Pixels> {
    // At a break GPUI can report the end of the preceding line. Place the
    // caret before the first glyph of the following line, matching hit tests.
    let breaks = line.wrap_boundaries();
    let glyph = |b: &gpui::WrapBoundary| &line.runs()[b.run_ix].glyphs[b.glyph_ix];
    let row = breaks.partition_point(|b| glyph(b).index <= index);
    let offset = if row == 0 {
        px(0.)
    } else {
        glyph(&breaks[row - 1]).position.x
    };
    point(
        line.unwrapped_layout.x_for_index(index) - offset,
        height * row,
    )
}

fn follow_caret(
    old: Pixels,
    caret: Pixels,
    thickness: Pixels,
    extent: Pixels,
    viewport: Pixels,
) -> Pixels {
    // Do not jump the text while the caret is already in view. Deleting a
    // long suffix or growing the field may reduce the maximum scroll offset.
    let limit = (extent - viewport).max(px(0.));
    old.min(caret)
        .max(caret + thickness - viewport)
        .min(limit)
        .max(px(0.))
}

fn shape_input(
    text: String,
    marked_range: Option<Range<usize>>,
    selection: &Range<usize>,
    wrap: Option<Pixels>,
    p: &Palette,
    window: &Window,
) -> gpui::WrappedLine {
    // Split runs at both selection and composition boundaries. GPUI paints
    // backgrounds and underlines across its actual glyph wrap boundaries.
    let style = window.text_style();
    let mark = marked_range.unwrap_or(0..0);
    let mut breaks = [
        0,
        text_input::clamp_utf8_offset(&text, mark.start, false),
        text_input::clamp_utf8_offset(&text, mark.end, true),
        selection.start,
        selection.end,
        text.len(),
    ];
    breaks.sort_unstable();
    let runs: Vec<_> = breaks
        .windows(2)
        .filter(|pair| pair[0] != pair[1])
        .map(|pair| {
            let selected = selection.contains(&pair[0]);
            let color = tint(if selected {
                p.selection_text
            } else {
                p.control_text
            });
            TextRun {
                len: pair[1] - pair[0],
                font: style.font(),
                color,
                background_color: selected.then(|| tint(p.selection_bg)),
                underline: mark.contains(&pair[0]).then_some(UnderlineStyle {
                    color: Some(color),
                    thickness: px(1.),
                    wavy: false,
                }),
                strikethrough: None,
            }
        })
        .collect();
    // The edit state is a single logical line. Only the definition wraps.
    window
        .text_system()
        .shape_text(
            text.into(),
            style.font_size.to_pixels(window.rem_size()),
            &runs,
            wrap,
            None,
        )
        .ok()
        .and_then(|mut lines| lines.pop())
        .unwrap_or_default()
}

pub(super) fn input_editor(
    view: gpui::Entity<GpuiCalc>,
    target: InputTarget,
    label: gpui::SharedString,
    text: &str,
    selection: &Selection,
    marked_range: Option<Range<usize>>,
    focused: bool,
    focus_handle: FocusHandle,
    selecting: bool,
    layout: Rc<RefCell<InputLayout>>,
    p: &'static Palette,
    on_mouse_down: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    on_mouse_up: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
    on_mouse_up_out: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
) -> gpui::AnyElement {
    let index = input_index(target);
    let multiline = target == InputTarget::CoordinateDefinition;
    let paint_view = view;
    let caret = text_input::clamp_utf8_offset(text, selection.cursor(), false);
    let selection = text_input::clamp_utf8_offset(text, selection.range.start, false)
        ..text_input::clamp_utf8_offset(text, selection.range.end, true);
    let text = text.to_owned();
    let canvas = canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| {
            let caret_width = px(1.);
            let wrap = multiline.then_some((bounds.size.width - caret_width).max(px(1.)));
            let line = shape_input(text, marked_range, &selection, wrap, p, window);
            let line_height = window.line_height();
            let cursor = caret_position(&line, caret, line_height);
            let extent = line.size(line_height);
            let mut scroll = Point::default();
            if focused {
                let previous = layout.borrow().lines[index]
                    .as_ref()
                    .map(|l| l.scroll)
                    .unwrap_or_default();
                if multiline {
                    scroll.y = follow_caret(
                        previous.y,
                        cursor.y,
                        line_height,
                        extent.height,
                        bounds.size.height,
                    );
                } else {
                    scroll.x = follow_caret(
                        previous.x,
                        cursor.x,
                        caret_width,
                        extent.width + caret_width,
                        bounds.size.width,
                    );
                }
                window.handle_input(
                    &focus_handle,
                    ElementInputHandler::new(bounds, paint_view.clone()),
                    cx,
                );
            }
            let top = if multiline {
                px(0.)
            } else {
                ((bounds.size.height - line_height) / 2.).max(px(0.))
            };
            let origin = bounds.origin + point(px(0.), top) - scroll;
            if !selection.is_empty() {
                let _ = line.paint_background(
                    origin,
                    line_height,
                    gpui::TextAlign::Left,
                    Some(bounds),
                    window,
                    cx,
                );
            }
            let _ = line.paint(
                origin,
                line_height,
                gpui::TextAlign::Left,
                Some(bounds),
                window,
                cx,
            );
            if focused && selection.is_empty() {
                window.paint_quad(fill(
                    Bounds::new(origin + cursor, size(caret_width, line_height)),
                    tint(p.control_focus_border),
                ));
            }

            layout.borrow_mut().lines[index] = Some(PaintedLine {
                line,
                line_height,
                origin,
                scroll,
            });

            if selecting {
                // These closures are invoked only on subsequent input events,
                // not while this frame is being rendered or painted.
                let move_view = paint_view.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _window, cx| {
                    if phase != DispatchPhase::Bubble {
                        return;
                    }
                    let _ = move_view.update(cx, |this, cx| {
                        if this.selecting_input == Some(target)
                            && let Some(cursor) =
                                this.input_byte_index_for_point(target, event.position)
                        {
                            this.selections[index].select_to(cursor);
                            cx.notify();
                        }
                    });
                });
                let up_view = paint_view.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _window, cx| {
                    if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
                        return;
                    }
                    let _ = up_view.update(cx, |this, cx| {
                        if this.selecting_input == Some(target) {
                            this.selecting_input = None;
                            cx.notify();
                        }
                    });
                });
            }
        },
    );
    div()
        .flex()
        .flex_col()
        .w_full()
        .flex_shrink_0()
        .gap(dp(metrics::GAP_HAIRLINE))
        .when(!label.is_empty(), |row| {
            row.child(
                div()
                    .h(dp(metrics::FIELD_LABEL_H))
                    .line_height(dp(metrics::FIELD_LABEL_H))
                    .text_color(tint(p.muted))
                    .child(label),
            )
        })
        .child(
            div()
                .w_full()
                .h(dp(if target == InputTarget::CoordinateDefinition {
                    metrics::COORDINATE_EDITOR_H
                } else if target == InputTarget::Unit(UnitField::ConvertedValue) {
                    metrics::RESULT_H
                } else {
                    metrics::FIELD_H
                }))
                .px(dp(metrics::GAP_TIGHT))
                .when(multiline, |field| field.py(dp(metrics::GAP_HAIRLINE)))
                .overflow_hidden()
                .border_1()
                .border_color(tint(if focused {
                    p.control_focus_border
                } else {
                    p.border
                }))
                .when(!focused, |input| {
                    input.hover(|style| style.border_color(tint(p.control_hover_border)))
                })
                .bg(tint(p.control_bg))
                .text_color(tint(p.control_text))
                .text_size(dp(metrics::FONT_BODY as f32))
                .line_height(dp(metrics::FIELD_LABEL_H))
                .items_center()
                .cursor(gpui::CursorStyle::IBeam)
                .child(canvas.w_full().h_full())
                .on_mouse_down(MouseButton::Left, on_mouse_down)
                .on_mouse_up(MouseButton::Left, on_mouse_up)
                .on_mouse_up_out(MouseButton::Left, on_mouse_up_out),
        )
        .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caret_scroll_moves_only_at_field_edges_and_recovers_after_deletion() {
        let horizontal =
            |old, caret, width| follow_caret(px(old), px(caret), px(1.), px(width), px(64.));
        assert_eq!(horizontal(0., 101., 102.), px(38.));
        assert_eq!(horizontal(38., 82., 102.), px(38.));
        assert_eq!(horizontal(38., 19., 102.), px(19.));
        assert_eq!(horizontal(38., 13., 14.), px(0.));
    }

    #[test]
    fn entire_active_row_stays_visible_as_the_definition_wraps() {
        for dpi in [72, 96, 120, 144, 168, 192, 240, 288, 384] {
            let zoom = content_scale::logical_scale(dpi as f32 / 96.);
            let height = px(metrics::FIELD_LABEL_H * zoom);
            let viewport = px(metrics::COORDINATE_EDITOR_H * zoom - 2.)
                - px(2. * metrics::GAP_HAIRLINE * zoom);
            let mut scroll = px(0.);
            for row in (0_usize..12).chain((0_usize..12).rev()) {
                let top = height * row;
                scroll = follow_caret(scroll, top, height, height * 12_usize, viewport);
                assert!(scroll >= px(0.));
                assert!(top >= scroll);
                assert!(top + height <= scroll + viewport + px(0.001));
            }
            assert_eq!(scroll, px(0.));
        }
    }

    #[test]
    fn blank_field_uses_the_painted_caret_for_ime_and_hit_tests() {
        let origin = point(px(7.), px(12.));
        let height = px(18.);
        let line = PaintedLine {
            line: gpui::WrappedLine::default(),
            line_height: height,
            origin,
            scroll: Point::default(),
        };
        let field = Bounds::new(origin, size(px(120.), height));
        assert_eq!(line.index_at(origin), 0);
        assert_eq!(line.index_at(field.bottom_right()), 0);
        assert_eq!(
            line.range_bounds(0..0, field),
            Bounds::new(origin, size(px(1.), height))
        );
    }
}
