use std::{env, fmt::Write, net::SocketAddr, process::Stdio, time::Duration};

use serde_json::Value;
use tokio::{io::AsyncWriteExt, process::Command, time::timeout};

pub fn endpoint(live: &str, test_path: &str) -> Option<String> {
    match env::var("LABELDIFF_TEST_PROVIDER") {
        Err(env::VarError::NotPresent) => Some(live.to_owned()),
        Ok(addr) if matches!(env::var("APP_ENV").as_deref(), Ok("test")) => {
            let addr: SocketAddr = addr.parse().ok()?;
            addr.ip()
                .is_loopback()
                .then(|| format!("http://{addr}{test_path}"))
        }
        _ => None,
    }
}

pub fn secret(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| {
        !value.is_empty() && value.len() <= 512 && value.bytes().all(|byte| byte.is_ascii_graphic())
    })
}

pub async fn post(
    url: &str,
    key: &str,
    idempotency_key: Option<uuid::Uuid>,
    body: &Value,
) -> Result<(u16, Value), ()> {
    timeout(Duration::from_secs(8), async {
        let mut config = String::new();
        for (name, value) in [
            ("url", url.to_owned()),
            ("header", format!("Authorization: Bearer {key}")),
            ("header", "Content-Type: application/json".into()),
            ("data-binary", body.to_string()),
        ] {
            writeln!(
                config,
                "{name} = {}",
                serde_json::to_string(&value).map_err(|_| ())?
            )
            .map_err(|_| ())?;
        }
        if let Some(id) = idempotency_key {
            writeln!(config, "header = \"Idempotency-Key: {id}\"").map_err(|_| ())?;
        }
        let mut child = Command::new("curl")
            .args([
                "--disable",
                "--silent",
                "--noproxy",
                "*",
                "--proto",
                if url.starts_with("https:") {
                    "=https"
                } else {
                    "=http"
                },
                "--connect-timeout",
                "3",
                "--max-time",
                "7",
                "--max-filesize",
                "65536",
                "--write-out",
                "\n%{http_code}",
                "--config",
                "-",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .env_remove("OPENAI_API_KEY")
            .env_remove("RESEND_API_KEY")
            .env_remove("DATABASE_URL")
            .kill_on_drop(true)
            .spawn()
            .map_err(|_| ())?;
        let mut stdin = child.stdin.take().ok_or(())?;
        stdin.write_all(config.as_bytes()).await.map_err(|_| ())?;
        drop(stdin);
        let output = child.wait_with_output().await.map_err(|_| ())?;
        if !output.status.success() {
            return Err(());
        }
        let index = output
            .stdout
            .iter()
            .rposition(|byte| *byte == b'\n')
            .ok_or(())?;
        let (bytes, status) = (&output.stdout[..index], &output.stdout[index + 1..]);
        let status = std::str::from_utf8(status)
            .map_err(|_| ())?
            .parse()
            .map_err(|_| ())?;
        Ok((status, serde_json::from_slice(bytes).unwrap_or(Value::Null)))
    })
    .await
    .map_err(|_| ())?
}
