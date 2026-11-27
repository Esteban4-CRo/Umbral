use anyhow::{bail, Result};
use std::net::IpAddr;
use url::Url;

/// Never resolve a destination with the machine's DNS resolver.
pub fn validate_host(host: &str) -> Result<()> {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty()
        || host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        bail!("No se permiten direcciones locales o vacías");
    }
    if let Ok(ip) = host.trim_matches(['[', ']']).parse::<IpAddr>() {
        let forbidden = match ip {
            IpAddr::V4(v) => {
                v.is_private()
                    || v.is_loopback()
                    || v.is_link_local()
                    || v.is_unspecified()
                    || v.is_multicast()
                    || v.is_broadcast()
                    || v.octets()[0] == 0
            }
            IpAddr::V6(v) => {
                v.is_loopback()
                    || v.is_unspecified()
                    || v.is_multicast()
                    || v.is_unique_local()
                    || v.is_unicast_link_local()
                    || v.to_ipv4_mapped().is_some_and(|v| {
                        v.is_private() || v.is_loopback() || v.is_link_local() || v.is_unspecified()
                    })
            }
        };
        if forbidden {
            bail!("Las direcciones de la red local no se abren en Umbral");
        }
    }
    Ok(())
}

pub fn allowed_navigation(input: &str) -> bool {
    Url::parse(input).is_ok_and(|u| {
        matches!(u.scheme(), "https" | "http")
            && u.username().is_empty()
            && u.password().is_none()
            && u.host_str().is_some_and(|h| validate_host(h).is_ok())
    })
}

pub fn normalize(input: &str) -> Result<String> {
    let input = input.trim();
    if input.is_empty() {
        bail!("Escribe una dirección o una búsqueda");
    }
    let explicit = input.contains("://")
        || input.starts_with("javascript:")
        || input.starts_with("file:")
        || input.starts_with("data:")
        || input.starts_with("about:");
    let url = if explicit {
        Url::parse(input)?
    } else if input.chars().any(char::is_whitespace) || !input.contains('.') {
        let mut search = Url::parse("https://duckduckgo.com/")?;
        search.query_pairs_mut().append_pair("q", input);
        search
    } else {
        Url::parse(&format!("https://{input}"))?
    };
    if !allowed_navigation(url.as_str()) {
        bail!("Solo se admiten sitios HTTP/HTTPS públicos, sin credenciales en la URL");
    }
    Ok(url.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn addresses_and_searches() {
        assert_eq!(normalize("example.com").unwrap(), "https://example.com/");
        let search = Url::parse(&normalize("capas de cebolla & Rust").unwrap()).unwrap();
        assert_eq!(
            search.query_pairs().next().unwrap().1,
            "capas de cebolla & Rust"
        );
        assert!(allowed_navigation("https://example.com/a?q=uno#dos"));
    }
    #[test]
    fn rejects_local_and_executable_urls() {
        for value in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "data:text/html,x",
            "http://127.0.0.1",
            "http://[::1]",
            "http://10.0.0.1",
            "http://localhost",
            "https://user:pass@example.com",
        ] {
            assert!(!allowed_navigation(value), "{value}");
            assert!(normalize(value).is_err(), "{value}");
        }
    }
}
