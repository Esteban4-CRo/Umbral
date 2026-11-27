use anyhow::Result;
use std::sync::mpsc::Sender;
use umbral::address::allowed_navigation;
use wry::{PageLoadEvent, ProxyConfig, ProxyEndpoint, WebContext, WebView, WebViewBuilder};

#[derive(Debug)]
pub enum BrowserEvent {
    Location(String),
    Title(String),
    Loaded,
    Popup(String),
    Notice(String),
}

pub fn create(
    frame: &eframe::Frame,
    context: &mut WebContext,
    port: u16,
    sender: Sender<BrowserEvent>,
) -> Result<WebView> {
    let navigation = sender.clone();
    let title = sender.clone();
    let loading = sender.clone();
    let popup = sender.clone();
    let builder = WebViewBuilder::new_with_web_context(context)
        .with_url("about:blank")
        .with_visible(false)
        .with_incognito(true)
        .with_devtools(false)
        .with_general_autofill_enabled(false)
        .with_autoplay(false)
        .with_proxy_config(ProxyConfig::Socks5(ProxyEndpoint {
            host: "127.0.0.1".into(),
            port: port.to_string(),
        }))
        .with_permission_handler(|_| wry::PermissionResponse::Deny)
        .with_download_started_handler(move |_, _| {
            let _ = sender.send(BrowserEvent::Notice(
                "Las descargas están desactivadas en esta versión académica.".into(),
            ));
            false
        })
        .with_navigation_handler(move |url| {
            if url == "about:blank" {
                return true;
            }
            if allowed_navigation(&url) {
                let _ = navigation.send(BrowserEvent::Location(url));
                true
            } else {
                let _ = navigation.send(BrowserEvent::Notice(
                    "Se bloqueó una dirección local o un protocolo externo.".into(),
                ));
                false
            }
        })
        .with_document_title_changed_handler(move |value| {
            let _ = title.send(BrowserEvent::Title(value));
        })
        .with_on_page_load_handler(move |event, url| {
            if matches!(event, PageLoadEvent::Finished) && url != "about:blank" {
                let _ = loading.send(BrowserEvent::Location(url));
                let _ = loading.send(BrowserEvent::Loaded);
            }
        })
        .with_new_window_req_handler(move |url, _| {
            if allowed_navigation(&url) {
                let _ = popup.send(BrowserEvent::Popup(url));
            }
            wry::NewWindowResponse::Deny
        });
    #[cfg(target_os = "windows")]
    let builder = {
        use wry::WebViewBuilderExtWindows;
        // Custom arguments replace Wry's defaults; include the proxy explicitly.
        builder.with_additional_browser_args(format!(
            "--proxy-server=socks5://127.0.0.1:{port} --proxy-bypass-list=<-loopback> \
             --host-resolver-rules=\"MAP * ~NOTFOUND, EXCLUDE 127.0.0.1\" \
             --disable-quic --force-webrtc-ip-handling-policy=disable_non_proxied_udp \
             --disable-background-networking --disable-sync --no-first-run \
             --disable-features=msSmartScreenProtection,msWebOOUI,msPdfOOUI,DnsOverHttps"
        ))
    };
    let view = builder.build_as_child(frame)?;
    #[cfg(target_os = "linux")]
    {
        use webkit2gtk::{SettingsExt, WebViewExt};
        use wry::WebViewExtUnix;
        if let Some(settings) = view.webview().settings() {
            settings.set_enable_webrtc(false);
            settings.set_enable_dns_prefetching(false);
            settings.set_enable_media_stream(false);
        }
    }
    Ok(view)
}
