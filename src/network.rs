use anyhow::{Context, Result};
use arti_client::{config::TorClientConfigBuilder, TorClient};
use futures::StreamExt;
use serde::Deserialize;
use std::{
    path::PathBuf,
    sync::{mpsc, Arc},
    time::Duration,
};
use tokio::{
    net::TcpListener,
    sync::{mpsc as async_mpsc, Semaphore},
    time::timeout,
};
use tokio_util::compat::FuturesAsyncReadCompatExt;
use tor_proto::client::stream::ClientStreamCtrl;

#[derive(Clone, Debug)]
pub enum Event {
    Status(String),
    Ready,
    Error(String),
    Stream(String),
    Circuit(Vec<Vec<String>>),
    Transfer(u64, u64),
    Verified { is_tor: bool, ip: String },
    VerificationError(String),
}

pub enum Command {
    Verify,
}

pub struct Service {
    pub port: u16,
    pub events: mpsc::Receiver<Event>,
    pub commands: async_mpsc::UnboundedSender<Command>,
}

pub fn data_dir() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("UMBRAL_DATA_DIR") {
        return Ok(path.into());
    }
    Ok(directories::ProjectDirs::from("org", "Umbral", "Umbral")
        .context("No se encontró un directorio para los datos")?
        .data_local_dir()
        .into())
}

pub fn start() -> Result<Service> {
    // Reserve a loopback-only ephemeral port; no external proxy process.
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0))?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    let (send, events) = mpsc::channel();
    let (commands, recv) = async_mpsc::unbounded_channel();
    let root = data_dir()?;
    std::thread::Builder::new()
        .name("umbral-tor".into())
        .spawn(move || {
            let run = || -> Result<()> {
                let runtime = tokio::runtime::Runtime::new()?;
                runtime.block_on(serve(listener, root, port, send.clone(), recv))
            };
            if let Err(error) = run() {
                let _ = send.send(Event::Error(format!("{error:#}")));
            }
        })?;
    Ok(Service {
        port,
        events,
        commands,
    })
}

async fn serve(
    listener: std::net::TcpListener,
    root: PathBuf,
    port: u16,
    send: mpsc::Sender<Event>,
    mut commands: async_mpsc::UnboundedReceiver<Command>,
) -> Result<()> {
    let _ = send.send(Event::Status(
        "Preparando directorios y conexión Tor…".into(),
    ));
    let config =
        TorClientConfigBuilder::from_directories(root.join("state"), root.join("cache")).build()?;
    let client = TorClient::builder()
        .config(config)
        .create_unbootstrapped()?;
    let mut progress = client.bootstrap_events();
    let status_sender = send.clone();
    let monitor = tokio::spawn(async move {
        while let Some(status) = progress.next().await {
            let _ = status_sender.send(Event::Status(status.to_string()));
        }
    });
    timeout(Duration::from_secs(240), client.bootstrap())
        .await
        .context("Tor no se conectó en 4 minutos. Comprueba la red y vuelve a iniciar Umbral")??;
    monitor.abort();
    let _ = send.send(Event::Ready);
    let listener = TcpListener::from_std(listener)?;
    let slots = Arc::new(Semaphore::new(64));
    loop {
        tokio::select! {
            command = commands.recv() => match command {
                Some(Command::Verify) => {
                    let sender = send.clone();
                    tokio::spawn(async move {
                        let event = match verify(port).await {
                            Ok(result) => Event::Verified { is_tor: result.is_tor, ip: result.ip },
                            Err(error) => Event::VerificationError(format!("{error:#}")),
                        };
                        let _ = sender.send(event);
                    });
                }
                None => return Ok(()),
            },
            incoming = listener.accept() => {
                let (mut socket, _) = incoming?;
                let Ok(permit) = slots.clone().try_acquire_owned() else { continue; };
                let client = client.clone();
                let sender = send.clone();
                tokio::spawn(async move {
                    let _permit = permit;
                    let result = timeout(Duration::from_secs(20), crate::socks::handshake(&mut socket)).await;
                    let Ok(Ok((host, port))) = result else { return; };
                    // No TcpStream::connect fallback and no local DNS lookup.
                    match timeout(Duration::from_secs(90), client.connect((host.as_str(), port))).await {
                        Ok(Ok(stream)) => {
                            if crate::socks::reply(&mut socket, 0).await.is_err() { return; }
                            let _ = sender.send(Event::Stream(host));
                            if let Some(tunnel) = stream.client_stream_ctrl().and_then(|ctrl| ctrl.tunnel()) {
                                let paths = tunnel.all_paths().iter().map(|path| {
                                    path.iter().map(|hop| hop.to_string()).collect()
                                }).collect();
                                let _ = sender.send(Event::Circuit(paths));
                            }
                            let mut stream = stream.compat();
                            if let Ok((up, down)) = tokio::io::copy_bidirectional(&mut socket, &mut stream).await {
                                let _ = sender.send(Event::Transfer(up, down));
                            }
                        }
                        _ => { let _ = crate::socks::reply(&mut socket, 5).await; }
                    }
                });
            }
        }
    }
}

#[derive(Deserialize, Debug)]
pub struct Verification {
    #[serde(rename = "IsTor")]
    pub is_tor: bool,
    #[serde(rename = "IP")]
    pub ip: String,
}

pub async fn verify(port: u16) -> Result<Verification> {
    let proxy = reqwest::Proxy::all(format!("socks5h://127.0.0.1:{port}"))?;
    let client = reqwest::Client::builder()
        .no_proxy()
        .proxy(proxy)
        .timeout(Duration::from_secs(100))
        .build()?;
    client
        .get("https://check.torproject.org/api/ip")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await
        .context("No se recibió la respuesta de verificación de Tor Project")
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn unavailable_proxy_does_not_fall_back_to_direct_connection() {
        let socket = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = socket.local_addr().unwrap().port();
        drop(socket);
        let result =
            tokio::time::timeout(std::time::Duration::from_secs(5), super::verify(port)).await;
        assert!(result.expect("El rechazo local debe ser rápido").is_err());
    }
}
