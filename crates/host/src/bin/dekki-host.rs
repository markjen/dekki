//! Binary entrypoint for `dekki-host`.
//!
//! ```text
//! dekki-host [run] [--data-dir DIR] [--addr ADDR] [--origin ORIGIN]
//! dekki-host issue-credential --subject SUBJECT [--ttl-secs SECONDS]
//! dekki-host pairing-qr [--data-dir DIR] [--addr ADDR]
//! ```
//!
//! `run` (the default) starts the daemon: HTTPS on the bind address,
//! the `_dekki._tcp` mDNS advertisement, and the timer loop. It prints
//! one startup line with the host fingerprint, address and local code.
//!
//! `issue-credential` prints a signed reconnect credential for the
//! operator (the same issuer the pairing endpoint uses, without the
//! code check — the operator holds the data directory). Default TTL is
//! 30 days.
//!
//! `pairing-qr` prints the QR payload for this host (endpoint plus
//! fingerprint plus local code, #103) and its short authentication
//! string, so the operator can show them to a pairing client without
//! restarting the daemon.
//!
//! Configuration via environment, overridden by flags:
//!
//! * `DEKKI_HOST_DATA_DIR` — data directory (default: the platform
//!   data directory for `dekki-host`).
//! * `DEKKI_HOST_ADDR` — bind address (default `0.0.0.0:8443`).
//! * `DEKKI_HOST_ORIGIN` — the one allowed browser origin for CORS
//!   (default `http://localhost:8081`).
//!
//! The store is the memory store today: the SQLite store cannot serve
//! the service until #72 lands serde for `SessionState`, `TableEvent`
//! and `Principal` (see `dekki_host::Host`). Switching stores is one
//! line here once that lands.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dekki_host::pairing::{CREDENTIAL_TTL_S, Pairing, qr_host};
use dekki_host::{HostConfig, HostError, HostKey, LocalCode, ensure_data_dir, memory_host};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut command = "run";
    let mut data_dir_arg: Option<String> = None;
    let mut addr_arg: Option<String> = None;
    let mut origin_arg: Option<String> = None;
    let mut subject: Option<String> = None;
    let mut ttl_secs = CREDENTIAL_TTL_S;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "run" | "issue-credential" | "pairing-qr" => command = args[index].as_str(),
            "--data-dir" => {
                index += 1;
                data_dir_arg = Some(arg_value(&args, index, "--data-dir")?);
            }
            "--addr" => {
                index += 1;
                addr_arg = Some(arg_value(&args, index, "--addr")?);
            }
            "--origin" => {
                index += 1;
                origin_arg = Some(arg_value(&args, index, "--origin")?);
            }
            "--subject" => {
                index += 1;
                subject = Some(arg_value(&args, index, "--subject")?);
            }
            "--ttl-secs" => {
                index += 1;
                let raw = arg_value(&args, index, "--ttl-secs")?;
                ttl_secs = raw.parse().map_err(|_| "--ttl-secs must be a number")?;
            }
            "--help" | "-h" => {
                print_usage();
                return Ok(());
            }
            other => return Err(format!("unknown argument: {other}").into()),
        }
        index += 1;
    }

    let mut config = HostConfig::from_env()?;
    if let Some(dir) = data_dir_arg {
        config.data_dir = ensure_data_dir(PathBuf::from(dir))?;
    }
    if let Some(addr) = addr_arg {
        config.addr = addr
            .parse::<std::net::SocketAddr>()
            .map_err(|error| HostError::BindAddress(addr.clone(), error.to_string()))?;
    }
    if let Some(origin) = origin_arg {
        config.origin = origin
            .parse::<axum::http::HeaderValue>()
            .map_err(|error| HostError::Origin(origin.clone(), error.to_string()))?;
    }

    match command {
        "issue-credential" => {
            let subject = subject.ok_or("issue-credential needs --subject")?;
            let key = HostKey::load_or_create(&config.data_dir)?;
            let now_s = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let credential =
                dekki_host::pairing::issue_for_operator(&key, &subject, now_s, ttl_secs)?;
            println!("{credential}");
            Ok(())
        }
        "pairing-qr" => {
            let key = HostKey::load_or_create(&config.data_dir)?;
            let code = LocalCode::load_or_create(&config.data_dir)?;
            let pairing = Pairing::new(key, code);
            let payload = pairing.qr_payload(&qr_host(config.addr))?;
            println!("{}", payload.encode());
            println!("sas: {}", pairing.sas());
            Ok(())
        }
        _ => {
            let host = memory_host(config)?;
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()?;
            runtime.block_on(host.run())?;
            Ok(())
        }
    }
}

fn arg_value(
    args: &[String],
    index: usize,
    flag: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    args.get(index)
        .cloned()
        .ok_or_else(|| format!("{flag} needs a value").into())
}

fn print_usage() {
    println!(
        "dekki-host: the local Dekki host daemon\n\n\
         Usage:\n  \
         dekki-host [run] [--data-dir DIR] [--addr ADDR] [--origin ORIGIN]\n  \
         dekki-host issue-credential --subject SUBJECT [--ttl-secs SECONDS]\n  \
         dekki-host pairing-qr [--data-dir DIR] [--addr ADDR]\n\n\
         Environment: DEKKI_HOST_DATA_DIR, DEKKI_HOST_ADDR (default 0.0.0.0:8443),\n  \
         DEKKI_HOST_ORIGIN (default http://localhost:8081)"
    );
}
