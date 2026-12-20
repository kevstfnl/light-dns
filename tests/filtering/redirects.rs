use super::{client, fetch};
use crate::config::FilteringConfig;
use std::io;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

#[tokio::test]
async fn security_redirect_statuses_are_errors_even_with_valid_list_bodies() -> io::Result<()> {
    let client = client(&FilteringConfig::default())?;
    let target = std::net::TcpListener::bind("127.0.0.1:0")?;
    target.set_nonblocking(true)?;
    let target_url = format!("http://{}/private", target.local_addr()?);
    for status in [301, 302, 303, 307, 308] {
        for location in [
            target_url.as_str(),
            "/relative",
            "http://[::1]:1/private",
            "https://127.0.0.1:1/private",
            "file:///private",
            "http://user:password@127.0.0.1:1/private",
        ] {
            let source = TcpListener::bind("127.0.0.1:0").await?;
            let source_url = format!("http://{}/list", source.local_addr()?);
            let response = format!(
                "HTTP/1.1 {status} Redirect\r\nLocation: {location}\r\nContent-Length: 13\r\nConnection: close\r\n\r\nblocked.test\n"
            );
            let mut serve = tokio::spawn(async move {
                let (mut stream, _) = source.accept().await?;
                let mut headers = Vec::new();
                while headers.len() < 8192 && !headers.ends_with(b"\r\n\r\n") {
                    headers.push(stream.read_u8().await?);
                }
                stream.write_all(response.as_bytes()).await
            });
            let result = fetch(&client, &source_url, 1024).await;
            match tokio::time::timeout(std::time::Duration::from_secs(2), &mut serve).await {
                Ok(result) => result??,
                Err(_) => {
                    serve.abort();
                    let _ = serve.await;
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "fixture HTTP expirée",
                    ));
                }
            }
            assert!(result.is_err(), "{status} {location}");
            assert!(
                matches!(target.accept(), Err(error) if error.kind() == io::ErrorKind::WouldBlock),
                "cible contactée : {status} {location}"
            );
        }
    }
    Ok(())
}
