use crate::browser::{self, BrowserEvent};
use eframe::egui::{self, Color32, RichText, Vec2};
use std::{sync::mpsc, time::Duration};
use umbral::network::{self, Command, Event, Service};

const INK: Color32 = Color32::from_rgb(23, 51, 72);
const TEAL: Color32 = Color32::from_rgb(0, 112, 120);
const PAPER: Color32 = Color32::from_rgb(241, 246, 248);
const MUTED: Color32 = Color32::from_rgb(77, 99, 112);

#[derive(PartialEq)]
enum Screen {
    Home,
    Web,
    Lesson,
}

pub struct App {
    // Drop the native view before its context and temporary profile directory.
    web: Option<wry::WebView>,
    web_context: wry::WebContext,
    _profile: tempfile::TempDir,
    service: Service,
    browser_tx: mpsc::Sender<BrowserEvent>,
    browser_rx: mpsc::Receiver<BrowserEvent>,
    logo: egui::TextureHandle,
    screen: Screen,
    address: String,
    location: String,
    title: String,
    status: String,
    ready: bool,
    failed: bool,
    loading: bool,
    notice: String,
    verification: String,
    verifying: bool,
    stream_count: u64,
    transferred: u64,
    last_host: String,
    circuit: Vec<Vec<String>>,
    pending_url: Option<String>,
    step: usize,
    message: String,
    lesson_message: String,
    zoom: f64,
    bounds: Option<(i32, i32, u32, u32)>,
    visible: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> anyhow::Result<Self> {
        let mut visuals = egui::Visuals::light();
        visuals.panel_fill = Color32::WHITE;
        visuals.override_text_color = Some(INK);
        visuals.selection.bg_fill = Color32::from_rgb(192, 226, 229);
        visuals.selection.stroke = egui::Stroke::new(1.0_f32, TEAL);
        cc.egui_ctx.set_visuals(visuals);
        cc.egui_ctx.style_mut(|s| {
            s.spacing.item_spacing = Vec2::new(10.0, 10.0);
            s.spacing.button_padding = Vec2::new(12.0, 8.0);
            s.text_styles
                .insert(egui::TextStyle::Body, egui::FontId::proportional(15.0));
            s.text_styles
                .insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
        });
        let rgba = image::load_from_memory(umbral::LOGO)?.to_rgba8();
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [rgba.width() as usize, rgba.height() as usize],
            rgba.as_raw(),
        );
        let logo = cc
            .egui_ctx
            .load_texture("logo-umbral", image, egui::TextureOptions::LINEAR);
        let profile_root = network::data_dir()?.join("profiles");
        std::fs::create_dir_all(&profile_root)?;
        let profile = tempfile::Builder::new()
            .prefix("session-")
            .tempdir_in(profile_root)?;
        let web_context = wry::WebContext::new(Some(profile.path().into()));
        let (browser_tx, browser_rx) = mpsc::channel();
        Ok(Self {
            web: None,
            web_context,
            _profile: profile,
            service: network::start()?,
            browser_tx,
            browser_rx,
            logo,
            screen: Screen::Home,
            address: String::new(),
            location: String::new(),
            title: "Inicio".into(),
            status: "Conectando a Tor…".into(),
            ready: false,
            failed: false,
            loading: false,
            notice: String::new(),
            verification: "Aún sin comprobar".into(),
            verifying: false,
            stream_count: 0,
            transferred: 0,
            last_host: String::new(),
            circuit: Vec::new(),
            pending_url: None,
            step: 0,
            message: "Hola, este es un mensaje secreto".into(),
            lesson_message: "Hola, este es un mensaje secreto".into(),
            zoom: 1.0,
            bounds: None,
            visible: false,
        })
    }

    fn navigate(&mut self, input: &str) {
        match umbral::address::normalize(input) {
            Ok(url) if self.ready => {
                self.address = url.clone();
                self.pending_url = Some(url);
                self.screen = Screen::Web;
                self.loading = true;
                self.notice.clear();
            }
            Ok(_) => self.notice = "Espera a que Tor termine de conectarse para navegar.".into(),
            Err(e) => self.notice = e.to_string(),
        }
    }

    fn verify(&mut self) {
        if self.ready && !self.verifying {
            self.verifying = true;
            self.verification = "Consultando Tor Project…".into();
            if self.service.commands.send(Command::Verify).is_err() {
                self.verifying = false;
                self.verification = "El servicio Tor se cerró. Reinicia Umbral.".into();
            }
        }
    }

    fn events(&mut self) {
        while let Ok(event) = self.service.events.try_recv() {
            match event {
                Event::Status(s) => {
                    if !self.ready {
                        self.status = s;
                    }
                }
                Event::Ready => {
                    self.ready = true;
                    self.status = "Tor está conectado".into();
                }
                Event::Error(e) => {
                    self.ready = false;
                    self.failed = true;
                    self.status = "No se pudo conectar".into();
                    self.notice = format!("{e}. Cierra y vuelve a abrir Umbral para reintentar.");
                }
                Event::Stream(host) => {
                    self.stream_count += 1;
                    self.last_host = host;
                }
                Event::Transfer(up, down) => self.transferred += up + down,
                Event::Circuit(paths) => self.circuit = paths,
                Event::Verified { is_tor, ip } => {
                    self.verifying = false;
                    self.verification = if is_tor {
                        format!("Tor confirmado\nIP de salida: {ip}")
                    } else {
                        format!("No confirmado como Tor\nIP informada: {ip}")
                    };
                }
                Event::VerificationError(e) => {
                    self.verifying = false;
                    self.verification = format!("No se pudo comprobar: {e}");
                }
            }
        }
        while let Ok(event) = self.browser_rx.try_recv() {
            match event {
                BrowserEvent::Location(url) => {
                    self.location = url.clone();
                    self.address = url;
                }
                BrowserEvent::Title(title) => self.title = title,
                BrowserEvent::Loaded => self.loading = false,
                BrowserEvent::Popup(url) => self.navigate(&url),
                BrowserEvent::Notice(s) => self.notice = s,
            }
        }
    }

    fn chrome(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("brand")
            .frame(egui::Frame::new().fill(INK).inner_margin(12))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("umbral")
                            .size(25.0)
                            .strong()
                            .color(Color32::WHITE),
                    );
                    ui.add_space(16.0);
                    ui.label(
                        RichText::new("Navegación a través de Tor")
                            .color(Color32::from_rgb(198, 221, 230)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        crate::icons::tor_status(ui, self.ready);
                        ui.label(
                            RichText::new(if self.ready {
                                "Tor conectado"
                            } else if self.failed {
                                "Sin conexión"
                            } else {
                                "Conectando"
                            })
                            .color(Color32::WHITE),
                        );
                    });
                });
            });
        egui::TopBottomPanel::top("navigation")
            .frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(10))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let can_back = self
                        .web
                        .as_ref()
                        .is_some_and(|w| w.can_go_back().unwrap_or(false));
                    let can_forward = self
                        .web
                        .as_ref()
                        .is_some_and(|w| w.can_go_forward().unwrap_or(false));
                    if ui
                        .add_enabled(can_back, egui::Button::new("Atrás"))
                        .on_hover_text("Atrás")
                        .clicked()
                    {
                        if let Some(w) = &self.web {
                            let _ = w.go_back();
                            self.screen = Screen::Web;
                        }
                    }
                    if ui
                        .add_enabled(can_forward, egui::Button::new("Adelante"))
                        .on_hover_text("Adelante")
                        .clicked()
                    {
                        if let Some(w) = &self.web {
                            let _ = w.go_forward();
                            self.screen = Screen::Web;
                        }
                    }
                    if ui.button("Inicio").clicked() {
                        self.screen = Screen::Home;
                    }
                    let width = (ui.available_width() - 126.0).max(150.0);
                    let response = ui.add_sized(
                        [width, 34.0],
                        egui::TextEdit::singleline(&mut self.address)
                            .hint_text("Dirección web o búsqueda")
                            .id(egui::Id::new("address")),
                    );
                    let enter =
                        response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if enter
                        || ui
                            .add_enabled(self.ready, egui::Button::new("Ir"))
                            .clicked()
                    {
                        self.navigate(&self.address.clone());
                    }
                    if ui
                        .add_enabled(self.web.is_some(), egui::Button::new("↻"))
                        .on_hover_text("Recargar")
                        .clicked()
                    {
                        if let Some(w) = &self.web {
                            let _ = w.reload();
                            self.screen = Screen::Web;
                        }
                    }
                });
            });
        egui::TopBottomPanel::bottom("footer")
            .frame(egui::Frame::new().fill(PAPER).inner_margin(8))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(if self.loading {
                            "Cargando página…"
                        } else {
                            "Proyecto académico · Rust + Arti"
                        })
                        .size(12.0)
                        .color(MUTED),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("+").clicked() {
                            self.zoom = (self.zoom + 0.1).min(2.0);
                            if let Some(w) = &self.web {
                                let _ = w.zoom(self.zoom);
                            }
                        }
                        ui.label(format!("{:.0}%", self.zoom * 100.0));
                        if ui.small_button("−").clicked() {
                            self.zoom = (self.zoom - 0.1).max(0.5);
                            if let Some(w) = &self.web {
                                let _ = w.zoom(self.zoom);
                            }
                        }
                    });
                });
            });
        egui::SidePanel::left("sidebar").exact_width(232.0).resizable(false)
            .frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(18)).show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.image((self.logo.id(), Vec2::splat(115.0)));
                    ui.add_space(6.0);
                    if ui.selectable_label(self.screen != Screen::Lesson, "Navegador").clicked() {
                        self.screen = if self.location.is_empty() { Screen::Home } else { Screen::Web };
                    }
                    if ui.selectable_label(self.screen == Screen::Lesson, "Aula · Pasando la cebolla").clicked() { self.screen = Screen::Lesson; }
                    ui.add_space(18.0);
                    ui.label(RichText::new("Tu conexión").size(18.0).strong());
                    ui.label(RichText::new(&self.status).size(12.0).color(MUTED));
                    if !self.ready && !self.failed { ui.spinner(); }
                    ui.add_space(8.0);
                    for (n, title, description) in [(1, "Entrada", "Conoce el origen inmediato"), (2, "Intermedio", "Conecta los dos relés vecinos"), (3, "Salida", "Conecta con el sitio web")] {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{n}")).size(20.0).color(TEAL).strong());
                            ui.vertical(|ui| { ui.strong(title); ui.label(RichText::new(description).size(11.0).color(MUTED)); });
                        });
                        ui.add_space(4.0);
                    }
                    ui.label(RichText::new("Esquema para sitios públicos. Los servicios .onion usan otro recorrido.").size(11.0).color(MUTED));
                    if !self.circuit.is_empty() {
                        ui.collapsing("Ver saltos reales", |ui| {
                            ui.label(RichText::new("Última conexión abierta; puede ser un recurso de la página o la comprobación Tor.").size(11.0));
                            for (route, hops) in self.circuit.iter().enumerate() {
                                ui.strong(format!("Ruta {}", route + 1));
                                for (index, hop) in hops.iter().enumerate() {
                                    ui.label(RichText::new(format!("Salto {}: {}", index + 1, hop)).size(10.0));
                                }
                            }
                        });
                    }
                    ui.add_space(16.0);
                    if ui.add_enabled(self.ready && !self.verifying, egui::Button::new("Comprobar conexión Tor")).clicked() { self.verify(); }
                    ui.label(RichText::new(&self.verification).size(12.0));
                    ui.add_space(14.0);
                    ui.label(RichText::new(format!("{} conexiones abiertas\n{:.1} KiB en conexiones cerradas", self.stream_count, self.transferred as f64 / 1024.0)).size(11.0).color(MUTED));
                    if !self.last_host.is_empty() { ui.label(RichText::new(format!("Último destino solicitado:\n{}", self.last_host)).size(11.0).color(MUTED)); }
                    ui.add_space(12.0);
                    ui.label(RichText::new("Umbral no es el Tor Browser oficial ni ofrece sus mismas protecciones contra rastreo.").size(11.0).color(MUTED));
                });
            });
    }

    fn home(&mut self, ui: &mut egui::Ui) {
        ui.add_space(28.0);
        ui.horizontal(|ui| {
            ui.add_space(28.0);
            ui.image((self.logo.id(), Vec2::splat(190.0)));
            ui.add_space(24.0);
            ui.vertical(|ui| {
                ui.add_space(20.0);
                ui.label(
                    RichText::new("Tu navegador.\nTres saltos.")
                        .size(40.0)
                        .strong()
                        .color(INK),
                );
                ui.add_space(12.0);
                ui.label("Explora la web y entiende el recorrido de tus datos.");
                ui.label(
                    RichText::new("Una interfaz propia, conectada a la red Tor.").color(MUTED),
                );
            });
        });
        ui.add_space(32.0);
        ui.indent("home-content", |ui| {
            ui.label(RichText::new("Abre tu primera página").size(23.0).strong());
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                for (label, url) in [("Verificar en Tor Project", "https://check.torproject.org/"), ("Wikipedia", "https://es.wikipedia.org/"), ("Buscar con DuckDuckGo", "https://duckduckgo.com/")] {
                    if ui.add_enabled(self.ready, egui::Button::new(label)).clicked() { self.navigate(url); }
                }
            });
            ui.add_space(26.0);
            ui.label(RichText::new("Del sobre a la conexión real").size(23.0).strong());
            ui.label("Abre cada capa, observa lo que conoce cada nodo y compara\nla dinámica de clase con una página que viaja por Tor.");
            ui.add_space(8.0);
            if ui.button("Abrir la actividad del aula").clicked() { self.screen = Screen::Lesson; }
            ui.add_space(24.0);
            ui.label(RichText::new("La primera conexión puede tardar varios minutos.\nLa navegación se habilita cuando Arti termina de conectarse.").size(13.0).color(MUTED));
        });
    }

    fn lesson(&mut self, ui: &mut egui::Ui) {
        ui.add_space(15.0);
        ui.heading("Pasando la cebolla");
        ui.label("Ana > Nodo 1 > Nodo 2 > Nodo 3 > Carla");
        ui.label(RichText::new("Dinámica local, independiente de la conexión Tor. No envía este mensaje a Internet.").size(13.0).color(MUTED));
        ui.add_space(12.0);
        ui.label("Mensaje de Ana");
        ui.add(
            egui::TextEdit::multiline(&mut self.message)
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        );
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !self.message.trim().is_empty(),
                    egui::Button::new("Encapsular / reiniciar"),
                )
                .clicked()
            {
                self.step = 0;
                self.lesson_message = self.message.clone();
            }
            if ui
                .add_enabled(self.step < 4, egui::Button::new("Siguiente paso"))
                .clicked()
            {
                self.step += 1;
            }
            ui.label(format!("Paso {} de 4", self.step));
        });
        ui.add_space(18.0);
        let (heading, detail, package) = match self.step {
            0 => ("Origen · Ana encapsula", "Primero prepara el sobre del Nodo 3 para Carla, luego el del Nodo 2 y finalmente el del Nodo 1.", "[ Nodo 1 [ Nodo 2 [ Nodo 3 [ mensaje ] ] ] ]"),
            1 => ("Nodo 1 · Retira la primera capa", "Recibe de Ana. Solo ve que debe reenviar al Nodo 2; el mensaje sigue dentro de dos sobres.", "[ Nodo 2 [ Nodo 3 [ mensaje ] ] ]"),
            2 => ("Nodo 2 · Retira la segunda capa", "Recibe del Nodo 1 y reenvía al Nodo 3. No necesita saber quién es Ana ni quién es Carla.", "[ Nodo 3 [ mensaje ] ]"),
            3 => ("Nodo 3 · Abre el último sobre", "Recibe del Nodo 2, descubre el destino Carla y ve el mensaje en esta dinámica de papel.", "[ mensaje ]"),
            _ => ("Destino · Carla recibe", "El mensaje llega intacto desde el Nodo 3. Cada nodo retiró exactamente una capa.", "Mensaje entregado"),
        };
        ui.label(RichText::new(heading).size(25.0).strong().color(TEAL));
        ui.label(detail);
        ui.add_space(18.0);
        ui.label(RichText::new(package).monospace().size(21.0));
        ui.add_space(12.0);
        if self.step >= 3 {
            ui.label(RichText::new(&self.lesson_message).size(20.0).strong());
        } else {
            ui.label("Vista del nodo: contenido oculto.");
        }
        ui.add_space(24.0);
        ui.strong("Para discutir en grupo");
        ui.label("¿Qué conocía cada participante? ¿Por qué se encapsula desde el final?");
        ui.label("¿Puede el nodo de salida leer el contenido de una página HTTPS?");
        ui.add_space(12.0);
        ui.label("En la web real, HTTPS mantiene cifrado el contenido entre el navegador y el sitio, incluso frente al nodo de salida. Los sobres de esta actividad no representan esa capa adicional.");
        ui.label("El nodo de entrada conoce el origen inmediato; el nodo de salida conoce el destino. El nodo intermedio no conoce ambos extremos.");
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        #[cfg(target_os = "linux")]
        while gtk::events_pending() {
            gtk::main_iteration_do(false);
        }
        self.events();
        self.chrome(ctx);
        if let Some(url) = self.pending_url.take() {
            if self.web.is_none() {
                match browser::create(
                    frame,
                    &mut self.web_context,
                    self.service.port,
                    self.browser_tx.clone(),
                ) {
                    Ok(view) => self.web = Some(view),
                    Err(e) => {
                        self.notice = format!("No se pudo iniciar el motor web: {e}. Consulta los requisitos del README.");
                        self.loading = false;
                        self.screen = Screen::Home;
                    }
                }
            }
            if let Some(web) = &self.web {
                if let Err(e) = web.load_url(&url) {
                    self.notice = e.to_string();
                    self.loading = false;
                }
            }
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(PAPER).inner_margin(18))
            .show(ctx, |ui| {
                if !self.notice.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(Color32::from_rgb(153, 50, 30), &self.notice);
                        if ui.small_button("Cerrar aviso").clicked() {
                            self.notice.clear();
                        }
                    });
                }
                if self.screen == Screen::Web && self.web.is_some() {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&self.title).strong());
                        if self.loading {
                            ui.spinner();
                        }
                    });
                    let rect = ui.available_rect_before_wrap();
                    let scale = ctx.pixels_per_point();
                    let bounds = (
                        (rect.min.x * scale) as i32,
                        (rect.min.y * scale) as i32,
                        (rect.width().max(1.0) * scale) as u32,
                        (rect.height().max(1.0) * scale) as u32,
                    );
                    if self.bounds != Some(bounds) {
                        if let Some(web) = &self.web {
                            let _ = web.set_bounds(wry::Rect {
                                position: wry::dpi::PhysicalPosition::new(bounds.0, bounds.1)
                                    .into(),
                                size: wry::dpi::PhysicalSize::new(bounds.2, bounds.3).into(),
                            });
                        }
                        self.bounds = Some(bounds);
                    }
                } else {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        if self.screen == Screen::Lesson {
                            self.lesson(ui);
                        } else {
                            self.home(ui);
                        }
                    });
                }
            });
        let visible = self.screen == Screen::Web && self.ready && self.web.is_some();
        if visible != self.visible {
            if let Some(web) = &self.web {
                let _ = web.set_visible(visible);
            }
            self.visible = visible;
        }
        ctx.request_repaint_after(Duration::from_millis(100));
    }
}
