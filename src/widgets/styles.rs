//! The style scaling: the design constants and the CSS that renders
//! the design font sizes, paddings and badge geometry (in px) at the
//! board's current scale.

/// The design size of the game area: 1298x673 design pixels, the
/// shape the default window opens at (plus the header bar's height
/// on top). All board coordinates use this coordinate space and
/// are converted to fractions, so the board scales with the
/// window.
pub(crate) const DESIGN_WIDTH: f64 = 1298.0;

/// The design height of the game area.
pub(crate) const DESIGN_HEIGHT: f64 = 673.0;

/// The design height of the portrait board: the layout used when
/// the board is taller than wide, the shape a window manager snap
/// to half a monitor leaves behind. The width matches the
/// landscape design, so the generated font sizes work for both.
pub(crate) const PORTRAIT_DESIGN_HEIGHT: f64 = 1442.0;

/// The design height for the active layout.
pub(crate) fn design_height(portrait: bool) -> f64 {
    if portrait {
        PORTRAIT_DESIGN_HEIGHT
    } else {
        DESIGN_HEIGHT
    }
}

/// The board uses the portrait layout when it is taller than wide:
/// a window manager snap to half a monitor leaves exactly such a
/// shape.
pub(crate) fn is_portrait(width: f64, height: f64) -> bool {
    width < height
}

/// The scale that maps the active design board onto a board of
/// `width` x `height` without distorting it: the smaller of the two
/// axis scales. `BoardLayout::allocate` uses the same formula and
/// centers the content, so the styles and the geometry always agree,
/// whatever the window's aspect ratio.
pub(crate) fn uniform_scale(width: f64, height: f64, portrait: bool) -> f64 {
    (width / DESIGN_WIDTH).min(height / design_height(portrait))
}

/// The CSS that renders the design font sizes, paddings and badge
/// geometry (in px) at `scale` × the design size. `portrait`
/// selects the answer button radius for the portrait buttons,
/// which are taller than the landscape ones: the radius is half
/// the button height, so the pill ends keep their shape whatever
/// the button size.
pub(crate) fn scaled_fonts_css(scale: f64, portrait: bool) -> String {
    let px = |design: f64| (design * scale).round();
    // The portrait buttons are taller than the landscape ones, so
    // their pill ends need a scaled radius; the landscape buttons
    // keep the static 30px radius from the stylesheet.
    let answer_radius = if portrait {
        format!(".btn-answer {{ border-radius: {r}px; }}\n", r = px(45.0))
    } else {
        String::new()
    };
    format!(
        ".lbl-money {{ font-size: {money}px; }}\n\
         .question {{ font-size: {question}px; padding: {question_padding_y}px {question_padding_x}px; }}\n\
         .ladder {{ padding: {ladder_padding_y}px {ladder_padding_x}px; }}\n\
         .ladder-level {{ font-size: {ladder_level}px; min-height: {ladder_min_height}px; }}\n\
         .ladder-level.current {{ font-size: {ladder_level_current}px; }}\n\
         .lbl-lifeline-answer {{ font-size: {lifeline_answer}px; padding: {lifeline_answer_padding_y}px {lifeline_answer_padding_x}px; }}\n\
         .lbl-lifeline-50-50 {{ font-size: {lifeline_50_50}px; }}\n\
         .btn-lifeline-call, .btn-lifeline-audience {{ padding: {lifeline_icon_padding}px; }}\n\
         {answer_radius}\
         .btn-answer label {{ font-size: {answer_label}px; }}\n\
         .btn-answer .answer-letter {{ font-size: {answer_letter}px; min-width: {letter_min_width}px; \
         min-height: {letter_min_height}px; margin: {letter_margin_top}px 0 {letter_margin_bottom}px {letter_margin_left}px; }}\n\
         .welcome-title {{ font-size: {welcome_title}px; }}\n\
         .welcome-rules {{ font-size: {welcome_rules}px; }}\n\
         .welcome-details {{ font-size: {welcome_details}px; }}\n\
         .welcome-feedback {{ font-size: {welcome_feedback}px; }}\n\
         .end-message {{ font-size: {end_message}px; }}\n\
         .stats-name {{ font-size: {stats_name}px; }}\n\
         .stats-value {{ font-size: {stats_value}px; }}\n\
         .stats-tier-title {{ font-size: {stats_tier_title}px; }}\n\
         .btn-gold label {{ font-size: {btn_gold}px; }}\n\
         .btn-plain label {{ font-size: {btn_plain}px; }}\n\
         .btn-plain {{ padding: {btn_plain_padding_y}px {btn_plain_padding_x}px; \n\
         min-height: {btn_plain_min_height}px; }}\n\
         .screen-page {{ margin: {page_margin_y}px {page_margin_x}px; }}\n\
         .screen-panel {{ padding: {panel_padding_y}px {panel_padding_x}px; }}\n\
         .btn-gold {{ padding: {btn_gold_padding_y}px {btn_gold_padding_x}px; \
         min-height: {btn_gold_min_height}px; }}\n\
         .currency-btn {{ font-size: {currency_btn}px; min-height: {currency_btn_min_height}px; \
         padding: {currency_btn_padding_y}px {currency_btn_padding_x}px; }}\n\
         .timer-label {{ font-size: {timer_label}px; }}\n",
        // The portrait counter is left-aligned with the ladder,
        // so its text grows to the right; the smaller font keeps
        // even the biggest prize (£1,000,000) well inside the
        // window, clear of the right edge.
        money = px(if portrait { 24.0 } else { 36.0 }),
        question = px(24.0),
        question_padding_y = px(8.0),
        question_padding_x = px(24.0),
        ladder_padding_y = px(6.0),
        ladder_padding_x = px(14.0),
        ladder_level = px(16.0),
        ladder_min_height = px(30.0),
        ladder_level_current = px(19.0),
        lifeline_answer = px(20.0),
        lifeline_answer_padding_y = px(14.0),
        lifeline_answer_padding_x = px(24.0),
        lifeline_50_50 = px(17.0),
        lifeline_icon_padding = px(12.0),
        answer_label = px(20.0),
        answer_letter = px(20.0),
        letter_min_width = px(44.0),
        letter_min_height = px(44.0),
        letter_margin_top = px(7.0),
        letter_margin_bottom = px(7.0),
        letter_margin_left = px(12.0),
        welcome_title = px(44.0),
        welcome_rules = px(20.0),
        welcome_details = px(13.0),
        welcome_feedback = px(13.0),
        end_message = px(32.0),
        stats_name = px(18.0),
        stats_value = px(20.0),
        stats_tier_title = px(16.0),
        btn_plain = px(16.0),
        btn_plain_padding_y = px(8.0),
        btn_plain_padding_x = px(24.0),
        btn_plain_min_height = px(44.0),
        btn_gold = px(22.0),
        page_margin_y = px(16.0),
        page_margin_x = px(24.0),
        panel_padding_y = px(32.0),
        panel_padding_x = px(56.0),
        btn_gold_padding_y = px(8.0),
        btn_gold_padding_x = px(36.0),
        btn_gold_min_height = px(44.0),
        currency_btn = px(16.0),
        currency_btn_min_height = px(30.0),
        currency_btn_padding_y = px(2.0),
        currency_btn_padding_x = px(10.0),
        timer_label = px(24.0),
    )
}
