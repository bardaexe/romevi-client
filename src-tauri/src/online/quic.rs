// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Talking to a ROME VI server: QUIC on its one UDP port (session protocol 17).
//!
//! Every conversation the launcher has with a server (`PUBLIC 1`, `AUTH 1`, the `LAUNCHER 1`
//! lease) is a bidirectional stream the launcher opens, which starts with the same line as
//! before; the answers are lines too ([`Line`]). One connection ([`Link`]) carries all of a
//! join's streams. Nothing is spoken over TCP.
//!
//! **TLS.** TLS 1.3 (QUIC has nothing else), ALPN `romevi/1`, no SNI (the name given to the TLS
//! stack is the constant `romevi.server` and nobody checks it), no session tickets, no early
//! data. rustls with *ring*, as the rest of the launcher.
//!
//! **Trust.** A server's identity is its **key**: SHA-256 of its certificate's
//! SubjectPublicKeyInfo, 64 lowercase hex digits ([`Key`]). Dates and names in the certificate
//! are never checked; the key is, in constant time, and so is the TLS 1.3 CertificateVerify
//! signature made with it, so a server that copied another's certificate without its private key
//! is refused too. [`Trust::Key`] is the key the ROME VI portal vouches for (its server list and
//! page, and its join answer); [`Trust::Loopback`] takes any key, only for `127.0.0.1` and `::1`
//! ("On this PC"), and reports the key it saw. A server elsewhere without a key is never
//! contacted.
//!
//! **Runtime.** quinn runs on a tokio runtime of the launcher's own with one worker thread
//! (`romevi-quic`); the functions here block the calling thread, as the TCP code before did. One
//! client endpoint (one UDP socket) per address family is made on first use and shared, on the
//! loopback for servers on this PC (the firewall never asks about it); a join
//! that punches through the server's router brings its own socket ([`Link::connect_from`]).
//!
//! **Key log.** With `ROMEVI_KEYLOGFILE=<path>` in the launcher's environment, the TLS secrets
//! are appended to that file in the NSS key log format, which Wireshark reads to decrypt QUIC.
//! Off by default; nothing in Settings turns it on.

use std::fmt;
use std::future::Future;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use quinn::{ConnectionError, ReadError, TransportErrorCode, VarInt, WriteError};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{CertificateError, DigitallySignedStruct, SignatureScheme};

/// The ALPN of every ROME VI connection: the stream and datagram layout, not the protocol
/// version (that stays in each stream's first line).
pub(crate) const ALPN: &[u8] = b"romevi/1";
/// The name given to the TLS stack. Not sent (no SNI) and never checked.
pub(crate) const SERVER_NAME: &str = "romevi.server";
/// The longest line either side sends (the session protocol's frame limit).
pub(crate) const FRAME_LIMIT: usize = 8192;
/// TLS alert `no_application_protocol` as a QUIC error: the server speaks another layout.
const NO_APPLICATION_PROTOCOL: u8 = 120;
/// Silence that ends a connection (the server's own limit too).
const IDLE: Duration = Duration::from_secs(5);
/// How often QUIC itself tells the server the launcher is there, between requests.
const KEEP_ALIVE: Duration = Duration::from_secs(2);
/// A server key (a SHA-256), in bytes.
const KEY_LEN: usize = 32;
/// Hex digits per byte.
const HEX_DIGITS_PER_BYTE: usize = 2;
/// How much of a stream is read at a time, in bytes.
const READ_CHUNK: usize = 4096;
/// The server's close code: this player is banned.
const CLOSED_BANNED: u64 = 2;
/// The server's close code: it is restarting or shutting down.
const CLOSED_RESTARTING: u64 = 6;
/// The server's close code: it is full.
const CLOSED_BUSY: u64 = 7;

/// A server's key: SHA-256 of its certificate's SubjectPublicKeyInfo.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Key([u8; KEY_LEN]);

impl Key {
    /// 64 hex digits, either case, as the portal and servers write it.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        if text.len() != KEY_LEN * HEX_DIGITS_PER_BYTE {
            return None;
        }
        let mut key = [0u8; KEY_LEN];
        for (i, byte) in key.iter_mut().enumerate() {
            let at = HEX_DIGITS_PER_BYTE * i;
            *byte = u8::from_str_radix(text.get(at..at + HEX_DIGITS_PER_BYTE)?, 16).ok()?;
        }
        Some(Self(key))
    }

    /// The key of a DER certificate, or `None` if it does not parse.
    pub(crate) fn of_certificate(certificate: &[u8]) -> Option<Self> {
        let der = CertificateDer::from(certificate);
        let certificate = webpki::EndEntityCert::try_from(&der).ok()?;
        let digest = ring::digest::digest(
            &ring::digest::SHA256,
            certificate.subject_public_key_info().as_ref(),
        );
        Some(Self(digest.as_ref().try_into().ok()?))
    }

    /// Equal, in constant time.
    fn matches(&self, other: &Self) -> bool {
        self.0
            .iter()
            .zip(other.0.iter())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
    }
}

impl fmt::Display for Key {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|b| write!(formatter, "{b:02x}"))
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Key({self})")
    }
}

/// Which server key a connection accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Trust {
    /// Only this key: what the portal vouches for.
    Key(Key),
    /// Any key, for a loopback address only ("On this PC"); the key seen is reported.
    Loopback,
}

/// Why a connection could not be made, or ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    /// No answer on UDP within the time given.
    TimedOut,
    /// The server's key is not the one pinned, or it could not prove it holds it.
    Identity,
    /// The server speaks another ALPN: a newer layout than this launcher knows.
    Version,
    /// The server refused the connection (too many connections, or too many from this address).
    Refused,
    /// [`Trust::Loopback`] for an address that is not loopback.
    NotLoopback,
    /// The server closed the connection with this code (session protocol 17's close codes).
    Closed(u64),
    /// A sentence for the player as it is (the server did not answer, or not in time).
    Said(String),
    /// Anything else, in English.
    Other(String),
}

impl Failure {
    fn of(error: &ConnectionError) -> Self {
        match error {
            ConnectionError::TimedOut => Self::TimedOut,
            ConnectionError::ConnectionClosed(close)
                if close.error_code == TransportErrorCode::crypto(NO_APPLICATION_PROTOCOL) =>
            {
                Self::Version
            }
            ConnectionError::ConnectionClosed(close)
                if close.error_code == TransportErrorCode::CONNECTION_REFUSED =>
            {
                Self::Refused
            }
            ConnectionError::VersionMismatch => Self::Version,
            ConnectionError::ApplicationClosed(close) => Self::Closed(close.error_code.into()),
            other => Self::Other(other.to_string()),
        }
    }

    /// The sentence for the player.
    pub(crate) fn message(&self, address: SocketAddr) -> String {
        match self {
            Self::TimedOut => msg!(
                "Could not reach the server at {address} (timed out). It may be off, or its UDP port is not open to the internet. Some networks block UDP."
            ),
            Self::Identity => identity_mismatch(),
            Self::Version => {
                msg_str!("Update the ROME VI launcher to join this server.").to_owned()
            }
            Self::Refused | Self::Closed(CLOSED_BUSY) => {
                msg_str!("The server is busy. Try again in a moment.").to_owned()
            }
            Self::Closed(CLOSED_BANNED) => msg_str!("You are banned from this server.").to_owned(),
            Self::Closed(CLOSED_RESTARTING) => {
                msg_str!("The server is restarting or shutting down. Try again in a moment.")
                    .to_owned()
            }
            Self::Closed(_) => msg_str!("The server closed the connection.").to_owned(),
            Self::Said(text) => text.clone(),
            Self::NotLoopback | Self::Other(_) => {
                let error = match self {
                    Self::Other(error) => error.as_str(),
                    _ => "not a server on this PC",
                };
                msg!("Could not reach the server: {error}")
            }
        }
    }
}

/// What a player sees when a server's key is not the one the portal lists.
pub(crate) fn identity_mismatch() -> String {
    msg_str!("This server's identity does not match what the ROME VI portal lists. You were not connected. Try again in a minute; if it stays, tell the server's owner.").to_owned()
}

// ---- Runtime and endpoints -----------------------------------------------------------------

fn runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("romevi-quic")
            .enable_all()
            .build()
            .expect("the QUIC runtime starts")
    })
}

/// Runs `future` to its end on the QUIC runtime, blocking this thread. From inside another
/// runtime (where blocking is not allowed) it blocks a short-lived thread of its own instead.
pub(crate) fn block_on<F>(future: F) -> F::Output
where
    F: Future + Send,
    F::Output: Send,
{
    if tokio::runtime::Handle::try_current().is_ok() {
        std::thread::scope(|scope| {
            scope
                .spawn(|| runtime().block_on(future))
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
        })
    } else {
        runtime().block_on(future)
    }
}

/// The client endpoint for `remote`, made on first use: one per address family, and one more
/// per family on the loopback for servers on this PC.
fn endpoint(remote: SocketAddr) -> std::io::Result<quinn::Endpoint> {
    static V4: Mutex<Option<quinn::Endpoint>> = Mutex::new(None);
    static V6: Mutex<Option<quinn::Endpoint>> = Mutex::new(None);
    static V4_LOOPBACK: Mutex<Option<quinn::Endpoint>> = Mutex::new(None);
    static V6_LOOPBACK: Mutex<Option<quinn::Endpoint>> = Mutex::new(None);
    let local = local_toward(remote);
    let slot = match (local.is_ipv4(), local.ip().is_loopback()) {
        (true, false) => &V4,
        (false, false) => &V6,
        (true, true) => &V4_LOOPBACK,
        (false, true) => &V6_LOOPBACK,
    };
    let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(endpoint) = slot.as_ref() {
        return Ok(endpoint.clone());
    }
    let _runtime = runtime().enter();
    let endpoint = quinn::Endpoint::client(local)?;
    *slot = Some(endpoint.clone());
    Ok(endpoint)
}

/// The local address a client toward `remote` binds (any free port): the loopback of its family
/// for a server on this PC (a socket there is never offered to the firewall), every address of
/// its family otherwise.
fn local_toward(remote: SocketAddr) -> SocketAddr {
    let ip: std::net::IpAddr = match remote.ip() {
        std::net::IpAddr::V4(v4) if v4.is_loopback() => Ipv4Addr::LOCALHOST.into(),
        std::net::IpAddr::V6(v6) if v6.is_loopback() => Ipv6Addr::LOCALHOST.into(),
        std::net::IpAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
        std::net::IpAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
    };
    SocketAddr::new(ip, 0)
}

/// *ring*, as the rest of the launcher's TLS.
pub(crate) fn provider() -> Arc<CryptoProvider> {
    static PROVIDER: OnceLock<Arc<CryptoProvider>> = OnceLock::new();
    PROVIDER
        .get_or_init(|| Arc::new(rustls::crypto::ring::default_provider()))
        .clone()
}

// ---- Verifier and key log ------------------------------------------------------------------

/// The verifier: the pinned key (none: any, for loopback), and the TLS 1.3 signature made with
/// the certificate's key.
#[derive(Debug)]
struct Pin {
    key: Option<Key>,
    provider: Arc<CryptoProvider>,
    /// Set when the server was refused, to tell that apart from other handshake failures.
    refused: Arc<AtomicBool>,
}

impl Pin {
    fn refuse(&self) -> rustls::Error {
        self.refused.store(true, Ordering::Relaxed);
        rustls::Error::InvalidCertificate(CertificateError::ApplicationVerificationFailure)
    }
}

impl ServerCertVerifier for Pin {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        match (Key::of_certificate(end_entity), &self.key) {
            (Some(seen), Some(pinned)) if seen.matches(pinned) => {
                Ok(ServerCertVerified::assertion())
            }
            (Some(_), None) => Ok(ServerCertVerified::assertion()),
            _ => Err(self.refuse()),
        }
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        // QUIC is TLS 1.3 only.
        Err(self.refuse())
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
        .map_err(|_| self.refuse())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// A client configuration for one connection: TLS 1.3, the ALPN, the pin, no SNI, no
/// resumption and no early data; `refused` is set if the server's key or signature is refused.
fn client_config(
    key: Option<Key>,
    refused: Arc<AtomicBool>,
) -> Result<quinn::ClientConfig, Failure> {
    let provider = provider();
    let mut tls = rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|error| Failure::Other(error.to_string()))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Pin {
            key,
            provider,
            refused,
        }))
        .with_no_client_auth();
    tls.alpn_protocols = vec![ALPN.to_vec()];
    tls.enable_sni = false;
    tls.enable_early_data = false;
    tls.resumption = rustls::client::Resumption::disabled();
    if let Some(log) = super::keylog::key_log() {
        tls.key_log = log;
    }
    let crypto = quinn::crypto::rustls::QuicClientConfig::try_from(tls)
        .map_err(|error| Failure::Other(error.to_string()))?;
    let mut transport = quinn::TransportConfig::default();
    transport
        .max_idle_timeout(quinn::IdleTimeout::try_from(IDLE).ok())
        .keep_alive_interval(Some(KEEP_ALIVE))
        // The server opens no streams and sends the launcher no datagrams.
        .max_concurrent_bidi_streams(VarInt::from_u32(0))
        .max_concurrent_uni_streams(VarInt::from_u32(0))
        .datagram_receive_buffer_size(None);
    let mut config = quinn::ClientConfig::new(Arc::new(crypto));
    config.transport_config(Arc::new(transport));
    Ok(config)
}

// ---- Connections and streams ---------------------------------------------------------------

/// One QUIC connection to a server. Clones share it; it closes (code 0, "left") when the last
/// clone and the last of its [`Line`]s are dropped, or at [`Link::close`].
#[derive(Clone, Debug)]
pub(crate) struct Link {
    connection: quinn::Connection,
    key: Key,
    address: SocketAddr,
    /// The endpoint of a socket of its own ([`Link::connect_from`]), kept while the link lives.
    _own: Option<quinn::Endpoint>,
}

impl Link {
    /// Connects to `address` trusting `trust`, giving up after `timeout` without an answer.
    pub(crate) fn connect(
        address: SocketAddr,
        trust: Trust,
        timeout: Duration,
    ) -> Result<Self, Failure> {
        let pinned = match trust {
            Trust::Key(key) => Some(key),
            Trust::Loopback if address.ip().is_loopback() => None,
            Trust::Loopback => return Err(Failure::NotLoopback),
        };
        let endpoint = endpoint(address).map_err(|error| Failure::Other(error.to_string()))?;
        Self::connect_on(&endpoint, address, pinned, timeout)
    }

    /// [`Link::connect`] from `socket`, with the key pinned: the socket the join punched
    /// through the server's router from.
    pub(crate) fn connect_from(
        socket: std::net::UdpSocket,
        address: SocketAddr,
        key: Key,
        timeout: Duration,
    ) -> Result<Self, Failure> {
        let endpoint = {
            let _runtime = runtime().enter();
            quinn::Endpoint::new(
                Default::default(),
                None,
                socket,
                Arc::new(quinn::TokioRuntime),
            )
        };
        let endpoint = endpoint.map_err(|error| Failure::Other(error.to_string()))?;
        let mut link = Self::connect_on(&endpoint, address, Some(key), timeout)?;
        link._own = Some(endpoint);
        Ok(link)
    }

    fn connect_on(
        endpoint: &quinn::Endpoint,
        address: SocketAddr,
        pinned: Option<Key>,
        timeout: Duration,
    ) -> Result<Self, Failure> {
        let refused = Arc::new(AtomicBool::new(false));
        let config = client_config(pinned, refused.clone())?;
        let connection = block_on(async {
            let connecting = endpoint
                .connect_with(config, address, SERVER_NAME)
                .map_err(|error| Failure::Other(error.to_string()))?;
            match tokio::time::timeout(timeout, connecting).await {
                Err(_) => Err(Failure::TimedOut),
                Ok(Err(_)) if refused.load(Ordering::Relaxed) => Err(Failure::Identity),
                Ok(Err(error)) => Err(Failure::of(&error)),
                Ok(Ok(connection)) => Ok(connection),
            }
        })?;
        let key = connection
            .peer_identity()
            .and_then(|identity| identity.downcast::<Vec<CertificateDer<'static>>>().ok())
            .and_then(|chain| Key::of_certificate(chain.first()?))
            .ok_or(Failure::Identity)?;
        if pinned.is_some_and(|pinned| !pinned.matches(&key)) {
            connection.close(VarInt::from_u32(0), b"");
            return Err(Failure::Identity);
        }
        Ok(Self {
            connection,
            key,
            address,
            _own: None,
        })
    }

    /// The server's key: the one pinned, or the one seen on loopback.
    pub(crate) fn key(&self) -> Key {
        self.key
    }

    /// A new stream, whose exchanges each give up after `timeout`.
    pub(crate) fn open(&self, timeout: Duration) -> Result<Line, String> {
        let connection = self.connection.clone();
        let (send, recv) = block_on(async {
            tokio::time::timeout(timeout, connection.open_bi())
                .await
                .map_err(|_| Failure::TimedOut)?
                .map_err(|error| Failure::of(&error))
        })
        .map_err(|failure| failure.message(self.address))?;
        Ok(Line {
            send,
            recv,
            buffer: Vec::new(),
            timeout,
            address: self.address,
        })
    }

    /// Closes the connection: "left" (code 0).
    pub(crate) fn close(&self) {
        self.connection.close(VarInt::from_u32(0), b"");
    }

    /// Why the connection ended, if it did.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn ended(&self) -> Option<Failure> {
        self.connection
            .close_reason()
            .map(|error| Failure::of(&error))
    }
}

/// One stream on a [`Link`]: a line out, a line back.
pub(crate) struct Line {
    send: quinn::SendStream,
    recv: quinn::RecvStream,
    /// What was read past the last line.
    buffer: Vec<u8>,
    timeout: Duration,
    address: SocketAddr,
}

fn write_failure(error: WriteError) -> Failure {
    match error {
        WriteError::ConnectionLost(error) => Failure::of(&error),
        other => Failure::Other(other.to_string()),
    }
}

fn read_failure(error: ReadError) -> Failure {
    match error {
        ReadError::ConnectionLost(error) => Failure::of(&error),
        other => Failure::Other(other.to_string()),
    }
}

/// The server ended the stream, or sent something that is not a line.
fn no_answer() -> Failure {
    Failure::Said(msg_str!("The server did not answer.").to_owned())
}

impl Line {
    /// Sends `line` and reads the answer line (without its end).
    pub(crate) fn exchange(&mut self, line: &str) -> Result<String, String> {
        let address = self.address;
        let timeout = self.timeout;
        let frame = format!("{line}\n");
        block_on(async {
            tokio::time::timeout(timeout, async {
                self.send
                    .write_all(frame.as_bytes())
                    .await
                    .map_err(write_failure)?;
                self.read_line().await
            })
            .await
            .unwrap_or(Err(Failure::Said(
                msg_str!("The server did not answer in time.").to_owned(),
            )))
        })
        .map_err(|failure| failure.message(address))
    }

    async fn read_line(&mut self) -> Result<String, Failure> {
        loop {
            if let Some(end) = self.buffer.iter().position(|&b| b == b'\n') {
                let mut line: Vec<u8> = self.buffer.drain(..=end).collect();
                line.pop();
                if line.last() == Some(&b'\r') {
                    line.pop();
                }
                return String::from_utf8(line).map_err(|_| no_answer());
            }
            if self.buffer.len() > FRAME_LIMIT {
                return Err(no_answer());
            }
            let mut chunk = [0u8; READ_CHUNK];
            match self.recv.read(&mut chunk).await.map_err(read_failure)? {
                Some(read) => self.buffer.extend_from_slice(&chunk[..read]),
                None => return Err(no_answer()),
            }
        }
    }
}

mod data;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    /// What a fake server answers a line with: an answer, or nothing (the stream stays open).
    pub(crate) type Answerer = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

    /// A fake protocol 17 server on loopback: QUIC with an Ed25519 certificate, every stream
    /// answered line by line by an [`Answerer`].
    pub(crate) struct Fake {
        pub address: SocketAddr,
        /// Its key, as the portal would list it.
        pub key: Key,
        connections: Arc<AtomicUsize>,
        streams: Arc<AtomicUsize>,
        endpoint: quinn::Endpoint,
        task: tokio::task::JoinHandle<()>,
    }

    /// The server's certificate, always.
    #[derive(Debug)]
    struct Always(Arc<rustls::sign::CertifiedKey>);

    impl rustls::server::ResolvesServerCert for Always {
        fn resolve(
            &self,
            _hello: rustls::server::ClientHello<'_>,
        ) -> Option<Arc<rustls::sign::CertifiedKey>> {
            Some(self.0.clone())
        }
    }

    pub(crate) fn ed25519() -> rcgen::KeyPair {
        rcgen::KeyPair::generate_for(&rcgen::PKCS_ED25519).unwrap()
    }

    impl Fake {
        pub(crate) fn start(answer: Answerer) -> Self {
            let key = ed25519();
            Self::with(answer, ALPN, &key, &key)
        }

        /// The same on a port of its own, for another process.
        pub(crate) fn on(port: u16, answer: Answerer) -> Self {
            let key = ed25519();
            Self::made(port, answer, ALPN, &key, &key)
        }

        /// A server whose certificate holds `certified`'s public key but which signs the
        /// handshake with `signer`, offering `alpn`.
        pub(crate) fn with(
            answer: Answerer,
            alpn: &[u8],
            certified: &rcgen::KeyPair,
            signer: &rcgen::KeyPair,
        ) -> Self {
            Self::made(0, answer, alpn, certified, signer)
        }

        fn made(
            port: u16,
            answer: Answerer,
            alpn: &[u8],
            certified: &rcgen::KeyPair,
            signer: &rcgen::KeyPair,
        ) -> Self {
            let certificate = rcgen::CertificateParams::new(vec![SERVER_NAME.into()])
                .unwrap()
                .self_signed(certified)
                .unwrap();
            let der = certificate.der().clone();
            let key = Key::of_certificate(&der).unwrap();
            let signing = provider()
                .key_provider
                .load_private_key(rustls::pki_types::PrivateKeyDer::Pkcs8(
                    signer.serialize_der().into(),
                ))
                .unwrap();
            let certified = rustls::sign::CertifiedKey::new(vec![der], signing);
            let mut tls = rustls::ServerConfig::builder_with_provider(provider())
                .with_protocol_versions(&[&rustls::version::TLS13])
                .unwrap()
                .with_no_client_auth()
                .with_cert_resolver(Arc::new(Always(Arc::new(certified))));
            tls.alpn_protocols = vec![alpn.to_vec()];
            let crypto = quinn::crypto::rustls::QuicServerConfig::try_from(tls).unwrap();
            let config = quinn::ServerConfig::with_crypto(Arc::new(crypto));
            let _runtime = runtime().enter();
            let endpoint =
                quinn::Endpoint::server(config, SocketAddr::from((Ipv4Addr::LOCALHOST, port)))
                    .unwrap();
            let address = endpoint.local_addr().unwrap();
            let connections = Arc::new(AtomicUsize::new(0));
            let streams = Arc::new(AtomicUsize::new(0));
            let task = runtime().spawn({
                let endpoint = endpoint.clone();
                let (connections, streams) = (connections.clone(), streams.clone());
                async move {
                    while let Some(incoming) = endpoint.accept().await {
                        connections.fetch_add(1, Ordering::SeqCst);
                        tokio::spawn(serve(incoming, answer.clone(), streams.clone()));
                    }
                }
            });
            Fake {
                address,
                key,
                connections,
                streams,
                endpoint,
                task,
            }
        }

        /// The connections that reached it (handshakes started).
        pub(crate) fn connections(&self) -> usize {
            self.connections.load(Ordering::SeqCst)
        }

        /// The streams it was asked something on.
        pub(crate) fn streams(&self) -> usize {
            self.streams.load(Ordering::SeqCst)
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            self.endpoint.close(VarInt::from_u32(6), b"stopping");
            self.task.abort();
        }
    }

    async fn serve(incoming: quinn::Incoming, answer: Answerer, streams: Arc<AtomicUsize>) {
        let Ok(connection) = incoming.await else {
            return;
        };
        while let Ok((mut send, mut recv)) = connection.accept_bi().await {
            streams.fetch_add(1, Ordering::SeqCst);
            let answer = answer.clone();
            tokio::spawn(async move {
                let mut line = Vec::new();
                let mut byte = [0u8; 1];
                loop {
                    match recv.read(&mut byte).await {
                        Ok(Some(1)) if byte[0] == b'\n' => {
                            let text = String::from_utf8_lossy(&line).into_owned();
                            line.clear();
                            match answer(&text) {
                                Some(reply) => {
                                    if send
                                        .write_all(format!("{reply}\n").as_bytes())
                                        .await
                                        .is_err()
                                    {
                                        return;
                                    }
                                }
                                None => std::future::pending::<()>().await,
                            }
                        }
                        Ok(Some(_)) => line.push(byte[0]),
                        _ => return,
                    }
                }
            });
        }
    }

    const SHORT: Duration = Duration::from_millis(1500);

    fn echo() -> Answerer {
        Arc::new(|line: &str| Some(format!("ECHO {line}")))
    }

    #[test]
    fn a_server_that_says_nothing_is_told_from_one_that_refuses() {
        let address: SocketAddr = "203.0.113.4:46060".parse().unwrap();
        let silent =
            |failure: Failure| super::super::preflight::is_server_silent(&failure.message(address));
        assert!(silent(Failure::TimedOut) && silent(no_answer()));
        for heard in [
            Failure::Identity,
            Failure::Version,
            Failure::Refused,
            Failure::NotLoopback,
            Failure::Closed(CLOSED_BANNED),
            Failure::Closed(CLOSED_RESTARTING),
            Failure::Closed(CLOSED_BUSY),
            Failure::Other("aborted".into()),
        ] {
            assert!(!silent(heard.clone()), "{heard:?}");
        }
    }

    #[test]
    fn a_key_is_sha256_of_the_public_key_info() {
        // An Ed25519 SubjectPublicKeyInfo: SEQUENCE { SEQUENCE { OID 1.3.101.112 }, BIT STRING
        // key }, 44 bytes, as servers hash it.
        let pair = ed25519();
        let mut spki = vec![
            0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
        ];
        spki.extend_from_slice(pair.public_key_raw());
        let certificate = rcgen::CertificateParams::new(vec![SERVER_NAME.into()])
            .unwrap()
            .self_signed(&pair)
            .unwrap();
        let expected = ring::digest::digest(&ring::digest::SHA256, &spki);
        let key = Key::of_certificate(certificate.der()).unwrap();
        assert_eq!(key.0.as_slice(), expected.as_ref());
        assert_eq!(Key::of_certificate(b"not a certificate"), None);
        // Written as 64 lowercase hex, read back in either case.
        let text = key.to_string();
        assert_eq!(text.len(), 64);
        assert!(text
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
        assert_eq!(Key::parse(&text.to_uppercase()), Some(key));
        assert_eq!(Key::parse("abc"), None);
        assert_eq!(Key::parse(&"zz".repeat(32)), None);
    }

    #[test]
    fn the_pinned_key_connects_and_streams_answer_in_turn() {
        let fake = Fake::start(echo());
        let link = Link::connect(fake.address, Trust::Key(fake.key), SHORT).unwrap();
        assert_eq!(link.key(), fake.key);
        let mut line = link.open(SHORT).unwrap();
        assert_eq!(line.exchange("PUBLIC 1").unwrap(), "ECHO PUBLIC 1");
        assert_eq!(line.exchange("again").unwrap(), "ECHO again");
        let mut other = link.open(SHORT).unwrap();
        assert_eq!(other.exchange("AUTH 1").unwrap(), "ECHO AUTH 1");
        assert_eq!(fake.connections(), 1);
        assert_eq!(fake.streams(), 2);
        assert_eq!(link.ended(), None);
    }

    #[test]
    fn another_key_is_refused_before_anything_is_asked() {
        let fake = Fake::start(echo());
        let mut other = fake.key;
        other.0[0] ^= 1;
        assert_eq!(
            Link::connect(fake.address, Trust::Key(other), SHORT).err(),
            Some(Failure::Identity)
        );
        assert_eq!(fake.streams(), 0);
        assert!(Failure::Identity
            .message(fake.address)
            .contains("does not match what the ROME VI portal lists"));
    }

    #[test]
    fn the_right_key_with_a_bad_signature_is_refused() {
        // The certificate is the pinned key's, but the handshake is signed with another key: a
        // copied certificate without its private key.
        let (certified, signer) = (ed25519(), ed25519());
        let fake = Fake::with(echo(), ALPN, &certified, &signer);
        assert_eq!(
            Link::connect(fake.address, Trust::Key(fake.key), SHORT).err(),
            Some(Failure::Identity)
        );
        // Not on loopback trust either: the signature is always checked.
        assert_eq!(
            Link::connect(fake.address, Trust::Loopback, SHORT).err(),
            Some(Failure::Identity)
        );
    }

    #[test]
    fn loopback_trust_takes_any_key_on_loopback_only() {
        let fake = Fake::start(echo());
        let link = Link::connect(fake.address, Trust::Loopback, SHORT).unwrap();
        assert_eq!(link.key(), fake.key, "the key seen is reported");
        let remote = SocketAddr::from(([203, 0, 113, 9], fake.address.port()));
        assert_eq!(
            Link::connect(remote, Trust::Loopback, SHORT).err(),
            Some(Failure::NotLoopback)
        );
    }

    #[test]
    fn another_layout_asks_for_a_newer_launcher() {
        let key = ed25519();
        let fake = Fake::with(echo(), b"romevi/2", &key, &key);
        let failure = Link::connect(fake.address, Trust::Key(fake.key), SHORT).unwrap_err();
        assert_eq!(failure, Failure::Version);
        assert_eq!(
            failure.message(fake.address),
            "Update the ROME VI launcher to join this server."
        );
    }

    #[test]
    fn nothing_on_the_udp_port_times_out_and_says_udp() {
        let silent = std::net::UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = silent.local_addr().unwrap();
        /// The connection's timeout here.
        const TIMEOUT: Duration = Duration::from_millis(600);
        /// It gives up well within this.
        const GIVEN_UP_WITHIN: Duration = Duration::from_secs(3);
        let started = std::time::Instant::now();
        let failure = Link::connect(address, Trust::Key(Key([7; KEY_LEN])), TIMEOUT).unwrap_err();
        assert_eq!(failure, Failure::TimedOut);
        assert!(started.elapsed() < GIVEN_UP_WITHIN);
        let text = failure.message(address);
        assert!(
            text.contains(&address.to_string()) && text.contains("UDP"),
            "{text}"
        );
    }

    #[test]
    fn a_silent_stream_gives_up_after_its_timeout() {
        let fake = Fake::start(Arc::new(|_: &str| None));
        let link = Link::connect(fake.address, Trust::Key(fake.key), SHORT).unwrap();
        /// The stream's timeout here.
        const LINE_TIMEOUT: Duration = Duration::from_millis(400);
        let mut line = link.open(LINE_TIMEOUT).unwrap();
        assert_eq!(
            line.exchange("PUBLIC 1").unwrap_err(),
            "The server did not answer in time."
        );
    }

    #[test]
    fn blocking_works_from_inside_another_runtime() {
        let fake = Fake::start(echo());
        let other = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let key = other.block_on(async {
            Link::connect(fake.address, Trust::Loopback, SHORT)
                .unwrap()
                .key()
        });
        assert_eq!(key, fake.key);
    }

    #[test]
    fn a_server_on_this_pc_is_asked_from_the_loopback() {
        let local = |server: &str| local_toward(server.parse().unwrap()).to_string();
        assert_eq!(local("127.0.0.1:46060"), "127.0.0.1:0");
        assert_eq!(local("[::1]:46060"), "[::1]:0");
        for elsewhere in ["203.0.113.7:46060", "[2001:db8::1]:46060"] {
            let server: SocketAddr = elsewhere.parse().unwrap();
            let bound = local_toward(server);
            assert!(bound.ip().is_unspecified(), "{elsewhere}");
            assert_eq!((bound.is_ipv4(), bound.port()), (server.is_ipv4(), 0));
        }
    }
}
