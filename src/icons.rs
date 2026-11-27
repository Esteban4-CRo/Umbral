use eframe::egui::{self, Color32, Pos2, Stroke, Vec2};

/// Vector onion mark: no font glyphs or remote assets are needed.
pub fn tor_status(ui: &mut egui::Ui, connected: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(32.0), egui::Sense::hover());
    let c = rect.center();
    let painter = ui.painter();
    let purple = if connected {
        Color32::from_rgb(215, 166, 255)
    } else {
        Color32::from_gray(145)
    };
    if connected {
        for radius in (11..=16).rev() {
            painter.circle_filled(
                c,
                radius as f32,
                Color32::from_rgba_unmultiplied(185, 111, 255, 12),
            );
        }
    }
    painter.circle_filled(c + Vec2::new(0.0, 3.0), 10.0, purple);
    for width in [3.0, 6.0, 9.0] {
        let points: Vec<Pos2> = (0..=24)
            .map(|i| {
                let t = std::f32::consts::TAU * i as f32 / 24.0;
                c + Vec2::new(width * t.cos(), 3.0 + 9.0 * t.sin())
            })
            .collect();
        painter.add(egui::Shape::closed_line(
            points,
            Stroke::new(1.0_f32, Color32::from_rgb(68, 35, 90)),
        ));
    }
    for x in [-5.0, 0.0, 5.0] {
        painter.line_segment(
            [c + Vec2::new(0.0, -6.0), c + Vec2::new(x, -13.0)],
            Stroke::new(2.0_f32, purple),
        );
    }
}
