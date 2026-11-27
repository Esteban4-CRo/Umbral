mod browser;
mod icons;
mod ui;

use anyhow::{bail, Result};
use std::time::{Duration, Instant};
use umbral::network::{self, Command, Event};

fn check_tor() -> Result<()> {
    let service = network::start()?;
    let deadline = Instant::now() + Duration::from_secs(360);
    while Instant::now() < deadline {
        match service.events.recv_timeout(Duration::from_secs(1)) {
            Ok(Event::Ready) => {
                service.commands.send(Command::Verify)?;
            }
            Ok(Event::Status(s)) => eprintln!("{s}"),
            Ok(Event::Verified { is_tor, ip }) => {
                println!("{}", serde_json::json!({"IsTor": is_tor, "IP": ip}));
                if !is_tor {
                    bail!("Tor Project no identificó la conexión como Tor");
                }
                return Ok(());
            }
            Ok(Event::Error(e) | Event::VerificationError(e)) => bail!("{e}"),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                bail!("El servicio Tor se cerró")
            }
            _ => {}
        }
    }
    bail!("Se agotó el tiempo de comprobación")
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [arg] if arg == "--check-tor" => return check_tor(),
        [arg] if arg == "--help" || arg == "-h" => {
            println!("Umbral — navegador académico en Rust\n\nSin argumentos: interfaz gráfica\n--check-tor: comprobar conexión Tor real, con salida JSON\n--help: ayuda\n\nUMBRAL_DATA_DIR cambia la carpeta de datos de Arti.");
            return Ok(());
        }
        [] => {}
        _ => bail!("Argumento no reconocido. Usa --help."),
    }
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("DISPLAY").is_none() {
            bail!("Se necesita X11 o XWayland (variable DISPLAY). Consulta el README.");
        }
        std::env::set_var("GDK_BACKEND", "x11");
        gtk::init().map_err(|e| anyhow::anyhow!("No se pudo iniciar GTK: {e}"))?;
    }
    let rgba = image::load_from_memory(umbral::LOGO)?.to_rgba8();
    let icon = eframe::egui::IconData {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    };
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Umbral | Navegador Tor")
            .with_inner_size([1200.0, 820.0])
            .with_min_inner_size([960.0, 700.0])
            .with_icon(icon),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "Umbral",
        options,
        Box::new(|cc| Ok(Box::new(ui::App::new(cc)?))),
    )
    .map_err(|e| anyhow::anyhow!("No se pudo abrir la interfaz: {e}"))?;
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("Umbral: {error:#}");
        std::process::exit(1);
    }
}
