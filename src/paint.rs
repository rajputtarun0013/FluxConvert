use eframe::egui::*;
pub const BG: Color32 = Color32::from_rgb(15, 17, 23);
pub const PANEL: Color32 = Color32::from_rgb(23, 26, 34);
pub const HOVER: Color32 = Color32::from_rgb(37, 41, 54);
pub const EDGE: Color32 = Color32::from_rgb(48, 52, 65);
pub const WHITE: Color32 = Color32::from_rgb(241, 243, 252);
pub const SOFT: Color32 = Color32::from_rgb(161, 169, 191);
pub const PURPLE: Color32 = Color32::from_rgb(173, 157, 255);
pub const ACC: Color32 = Color32::from_rgb(120, 91, 234);
pub const TINT: Color32 = Color32::from_rgb(47, 41, 77);
pub const MINT: Color32 = Color32::from_rgb(94, 218, 182);
pub const PINK: Color32 = Color32::from_rgb(254, 144, 159);
pub fn font(size: f32) -> FontId {
    FontId::proportional(size)
}
pub fn text(p: &Painter, loc: Pos2, align: Align2, s: impl ToString, size: f32, col: Color32) {
    p.text(loc, align, s, font(size), col);
}
pub fn boxy(p: &Painter, r: Rect, radius: u8, fill: Color32, edge: Color32) {
    p.rect(
        r,
        radius,
        fill,
        Stroke::new(1_f32, edge),
        StrokeKind::Inside,
    );
}
pub fn icon(p: &Painter, at: Pos2, k: &str, col: Color32, d: f32) {
    let a = |x: f32, y: f32| at + vec2(x - 10., y - 10.) * (d / 20.);
    let s = Stroke::new((d * 0.085).max(1.4), col);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(pts.iter().map(|&(x, y)| a(x, y)).collect(), s));
    };
    let poly = |pts: &[(f32, f32)]| {
        p.add(Shape::convex_polygon(
            pts.iter().map(|&(x, y)| a(x, y)).collect(),
            col,
            Stroke::NONE,
        ));
    };
    let rect = |l, t, r, b| {
        p.rect_stroke(
            Rect::from_min_max(a(l, t), a(r, b)),
            2,
            s,
            StrokeKind::Middle,
        );
    };
    match k {
        "Video" => {
            rect(1.5, 4., 13., 16.);
            line(&[(13., 8.), (18.5, 5.), (18.5, 15.), (13., 12.)]);
        }
        "Audio" => {
            for (i, h) in [3., 6., 9., 5., 2.5].iter().enumerate() {
                let x = 2. + 4. * i as f32;
                line(&[(x, 10. - h), (x, 10. + h)]);
            }
        }
        "Image" => {
            rect(2., 2., 18., 18.);
            p.circle_filled(a(7., 7.), d * 0.09, col);
            line(&[(2., 15.), (7., 11.), (10., 14.), (14., 9.), (18., 13.)]);
        }
        "iPhone HDR" => {
            p.circle_stroke(at, d * 0.24, s);
            for n in 0..8 {
                let v = Vec2::angled(n as f32 * std::f32::consts::FRAC_PI_4) * d;
                p.line_segment([at + v * 0.37, at + v * 0.48], s);
            }
        }
        "bolt" => poly(&[(11., 0.), (3., 12.), (9., 12.)]),
        "play" => poly(&[(5., 2.), (18., 10.), (5., 18.)]),
        "plus" => {
            line(&[(2., 10.), (18., 10.)]);
            line(&[(10., 2.), (10., 18.)]);
        }
        "x" => {
            line(&[(4., 4.), (16., 16.)]);
            line(&[(16., 4.), (4., 16.)]);
        }
        "folder" => line(&[
            (1., 16.),
            (1., 4.),
            (8., 4.),
            (10., 6.),
            (19., 6.),
            (19., 16.),
            (1., 16.),
        ]),
        "tune" => {
            for (y, x) in [(4., 6.), (10., 14.), (16., 8.)] {
                line(&[(1., y), (x - 2., y)]);
                line(&[(x + 2., y), (19., y)]);
                p.circle_stroke(a(x, y), d * 0.1, s);
            }
        }
        "queue" => {
            for y in [4., 10., 16.] {
                line(&[(2., y), (4., y)]);
                line(&[(7., y), (18., y)]);
            }
        }
        "chip" => {
            rect(4., 4., 16., 16.);
            rect(8., 8., 12., 12.);
            for x in [7., 13.] {
                line(&[(x, 1.), (x, 4.)]);
                line(&[(x, 16.), (x, 19.)]);
                line(&[(1., x), (4., x)]);
                line(&[(16., x), (19., x)]);
            }
        }
        "arrow" => {
            line(&[(2., 10.), (18., 10.)]);
            line(&[(11., 3.), (18., 10.), (11., 17.)]);
        }
        "check" => line(&[(2., 10.), (8., 16.), (18., 4.)]),
        _ => (),
    }
}
pub fn logo(p: &Painter, r: Rect) {
    let pt = |x: f32, y: f32| r.min + vec2(x, y) * r.width() / 36.;
    let piece = |c, pts: &[(f32, f32)]| {
        p.add(Shape::convex_polygon(
            pts.iter().map(|&(x, y)| pt(x, y)).collect(),
            c,
            Stroke::NONE,
        ));
    };
    piece(PURPLE, &[(10., 3.), (36., 3.), (31., 11.), (5., 11.)]);
    piece(ACC, &[(5., 15.), (28., 15.), (23., 23.), (0., 23.)]);
    piece(MINT, &[(10., 23.), (20., 23.), (13., 34.), (3., 34.)]);
}
pub fn artwork(p: &Painter, c: Pos2, mode: &str) {
    for (i, r) in [95., 78., 62.].iter().enumerate() {
        p.circle_filled(
            c,
            *r,
            Color32::from_rgba_unmultiplied(129, 101, 255, 4 + i as u8 * 4),
        );
    }
    for (x, y, h, col) in [
        (-99., -22., 4., MINT),
        (93., 24., 5., PURPLE),
        (74., -46., 3., MINT),
        (-78., 47., 2., PURPLE),
    ] {
        let a = c + vec2(x, y);
        p.line_segment([a - vec2(h, 0.), a + vec2(h, 0.)], (1.7, col));
        p.line_segment([a - vec2(0., h), a + vec2(0., h)], (1.7, col));
    }
    let side = if mode == "Image" { "Video" } else { "Image" };
    let second = if mode == "Audio" { "Video" } else { "Audio" };
    for (dx, dy, k, fill, col) in [
        (-43., 6., side, Color32::from_rgb(31, 61, 65), MINT),
        (
            43.,
            6.,
            second,
            Color32::from_rgb(42, 49, 84),
            Color32::from_rgb(137, 165, 255),
        ),
    ] {
        let center = c + vec2(dx, dy);
        boxy(
            p,
            Rect::from_center_size(center, vec2(54., 58.)),
            10,
            fill,
            col.gamma_multiply(0.55),
        );
        icon(p, center + vec2(dx.signum() * 3., 0.), k, col, 25.);
    }
    let a = c - vec2(0., 3.);
    boxy(
        p,
        Rect::from_center_size(a, Vec2::splat(70.)),
        15,
        Color32::from_rgb(39, 34, 65),
        Color32::from_rgb(39, 34, 65),
    );
    boxy(
        p,
        Rect::from_center_size(a, Vec2::splat(64.)),
        13,
        ACC,
        PURPLE,
    );
    icon(
        p,
        a,
        if mode == "Video" { "play" } else { mode },
        WHITE,
        30.,
    );
}
pub fn action(ui: &mut Ui, r: Rect, k: &str, label: &str, style: u8) -> Response {
    let res = ui
        .allocate_rect(r, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let h = res.hovered();
    let (fill, edge, fg) = match style {
        1 => (
            if h {
                Color32::from_rgb(139, 112, 250)
            } else {
                ACC
            },
            Color32::TRANSPARENT,
            Color32::WHITE,
        ),
        2 => (TINT, Color32::TRANSPARENT, PURPLE),
        3 => (
            if h { HOVER } else { Color32::TRANSPARENT },
            Color32::TRANSPARENT,
            if h { WHITE } else { SOFT },
        ),
        4 => (if h { HOVER } else { PANEL }, EDGE, PINK),
        _ => (if h { HOVER } else { PANEL }, EDGE, WHITE),
    };
    let p = ui.painter();
    boxy(p, r, 9, fill, edge);
    let g = p.layout_no_wrap(label.to_string(), font(14.), fg);
    let sp = if k == "" {
        0.
    } else if label == "" {
        16.
    } else {
        25.
    };
    let left = r.center().x - (sp + g.size().x) / 2.;
    if !k.is_empty() {
        icon(p, pos2(left + 8., r.center().y), k, fg, 17.);
    }
    p.galley(pos2(left + sp, r.center().y - g.size().y / 2.), g, fg);
    res
}
pub fn theme(ctx: &Context) {
    let mut v = Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.extreme_bg_color = BG;
    v.window_stroke = (1., EDGE).into();
    v.override_text_color = Some(WHITE);
    v.selection.bg_fill = ACC;
    v.selection.stroke.color = WHITE;
    v.widgets.inactive.bg_fill = HOVER;
    v.widgets.inactive.bg_stroke = Stroke::new(1_f32, Color32::from_rgb(73, 80, 102));
    v.widgets.inactive.weak_bg_fill = HOVER;
    v.widgets.hovered.weak_bg_fill = TINT;
    v.widgets.hovered.bg_stroke = (1., PURPLE).into();
    v.widgets.active.bg_fill = ACC;
    v.widgets.noninteractive.bg_stroke = (1., EDGE).into();
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = 5.into();
        w.fg_stroke.color = WHITE;
    }
    ctx.set_visuals(v);
    let mut fonts = FontDefinitions::default();
    for file in ["segoeui.ttf", "Nirmala.ttf"] {
        if let Ok(data) = std::fs::read(format!("C:\\Windows\\Fonts\\{file}")) {
            fonts
                .font_data
                .insert(file.into(), FontData::from_owned(data).into());
            let family = fonts.families.get_mut(&FontFamily::Proportional).unwrap();
            if file.starts_with("segoe") {
                family.insert(0, file.into())
            } else {
                family.push(file.into())
            }
        }
    }
    ctx.set_fonts(fonts);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(9., 9.);
        s.spacing.button_padding = vec2(11., 7.);
        s.spacing.interact_size.y = 32.;
        s.spacing.combo_height = 330.;
        for t in [TextStyle::Body, TextStyle::Button] {
            s.text_styles.insert(t, font(14.));
        }
    });
}
