//! Small SOCKS5 CONNECT server. DNS names remain names until Arti handles them.
use anyhow::{bail, Result};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub async fn reply<S: AsyncWrite + Unpin>(socket: &mut S, status: u8) -> Result<()> {
    socket
        .write_all(&[5, status, 0, 1, 0, 0, 0, 0, 0, 0])
        .await?;
    Ok(())
}

pub async fn handshake<S: AsyncRead + AsyncWrite + Unpin>(socket: &mut S) -> Result<(String, u16)> {
    let version = socket.read_u8().await?;
    let count = socket.read_u8().await?;
    if version != 5 || count == 0 {
        bail!("Saludo SOCKS5 inválido");
    }
    let mut methods = vec![0; count as usize];
    socket.read_exact(&mut methods).await?;
    if !methods.contains(&0) {
        socket.write_all(&[5, 255]).await?;
        bail!("Método SOCKS no admitido");
    }
    socket.write_all(&[5, 0]).await?;
    let mut header = [0; 4];
    socket.read_exact(&mut header).await?;
    if header[0] != 5 || header[1] != 1 || header[2] != 0 {
        reply(socket, 7).await?;
        bail!("Solo se admite SOCKS CONNECT, sin UDP ni BIND");
    }
    let host = match header[3] {
        1 => {
            let mut octets = [0; 4];
            socket.read_exact(&mut octets).await?;
            std::net::Ipv4Addr::from(octets).to_string()
        }
        3 => {
            let size = socket.read_u8().await? as usize;
            let mut bytes = vec![0; size];
            socket.read_exact(&mut bytes).await?;
            String::from_utf8(bytes)?
        }
        4 => {
            let mut octets = [0; 16];
            socket.read_exact(&mut octets).await?;
            std::net::Ipv6Addr::from(octets).to_string()
        }
        _ => {
            reply(socket, 8).await?;
            bail!("Tipo de dirección no admitido");
        }
    };
    let port = socket.read_u16().await?;
    if port == 0 || crate::address::validate_host(&host).is_err() {
        reply(socket, 2).await?;
        bail!("Destino no admitido");
    }
    Ok((host, port))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn preserves_hostname_without_dns() {
        let (mut client, mut server) = tokio::io::duplex(128);
        let task = tokio::spawn(async move { handshake(&mut server).await });
        client.write_all(&[5, 1, 0]).await.unwrap();
        let mut greeting = [0; 2];
        client.read_exact(&mut greeting).await.unwrap();
        assert_eq!(greeting, [5, 0]);
        client.write_all(&[5, 1, 0, 3, 11]).await.unwrap();
        client.write_all(b"example.com").await.unwrap();
        client.write_all(&443_u16.to_be_bytes()).await.unwrap();
        assert_eq!(task.await.unwrap().unwrap(), ("example.com".into(), 443));
    }
    #[tokio::test]
    async fn denies_udp_and_local_addresses() {
        for request in [
            vec![5, 3, 0, 1, 8, 8, 8, 8, 0, 53],
            vec![5, 1, 0, 1, 127, 0, 0, 1, 0, 80],
        ] {
            let (mut client, mut server) = tokio::io::duplex(128);
            let task = tokio::spawn(async move { handshake(&mut server).await });
            client.write_all(&[5, 1, 0]).await.unwrap();
            let mut greeting = [0; 2];
            client.read_exact(&mut greeting).await.unwrap();
            client.write_all(&request).await.unwrap();
            let mut response = [0; 10];
            client.read_exact(&mut response).await.unwrap();
            assert_ne!(response[1], 0);
            assert!(task.await.unwrap().is_err());
        }
    }

    #[tokio::test]
    async fn rejects_unsupported_authentication() {
        let (mut client, mut server) = tokio::io::duplex(128);
        let task = tokio::spawn(async move { handshake(&mut server).await });
        client.write_all(&[5, 1, 2]).await.unwrap();
        let mut response = [0; 2];
        client.read_exact(&mut response).await.unwrap();
        assert_eq!(response, [5, 255]);
        assert!(task.await.unwrap().is_err());
    }

    #[tokio::test]
    async fn truncated_request_returns_error() {
        let (mut client, mut server) = tokio::io::duplex(128);
        let task = tokio::spawn(async move { handshake(&mut server).await });
        client.write_all(&[5, 1, 0]).await.unwrap();
        let mut response = [0; 2];
        client.read_exact(&mut response).await.unwrap();
        client.write_all(&[5, 1, 0, 3, 11, b'e']).await.unwrap();
        client.shutdown().await.unwrap();
        assert!(task.await.unwrap().is_err());
    }
}
