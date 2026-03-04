use clap::Parser;
use rustix::fs::{Mode, OFlags};
use rustix::mount;
use std::{env, process};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::prelude::*;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use rustix::mount::UnmountFlags;
use uds::{UnixSeqpacketConn, UnixSeqpacketListener, UnixSocketAddr};
use log::{info, error};
use rustix::path::Arg;

static NEED_UMOUNT: AtomicBool = AtomicBool::new(false);

#[derive(Parser, Debug)]
#[command(name = "preloader")]
struct Args {
    #[arg(value_name = "BINARY")]
    binary: String,
}

fn main() -> anyhow::Result<()> {
    env_logger::init();

    let current_exe = env::current_exe()?;

    if let Ok(ld_preload) = env::var("INJECT_PRELOAD") {
        // daemon
        let args = Args::parse();
        info!("Starting daemon mode with binary: {}", args.binary);

        let address = UnixSocketAddr::from_abstract(args.binary.as_bytes())?;
        info!("Binding to abstract Unix socket: {address:?}");
        let listener = UnixSeqpacketListener::bind_unix_addr(&address)?;

        let binary_fd = rustix::fs::open(&args.binary, OFlags::RDONLY | OFlags::CLOEXEC, Mode::empty())?;
        info!("Opened binary file, fd: {}", binary_fd.as_raw_fd());

        let binary_clone = Box::leak(Box::new(args.binary.clone()));
        ctrlc::set_handler(move || {
            if NEED_UMOUNT.load(Ordering::Acquire) {
                info!("Received Ctrl+C, unmounting...");
                let _ = mount::unmount(binary_clone.as_str(), UnmountFlags::DETACH);
            }
            process::exit(0);
        })?;

        info!("Mounting {} -> {}", current_exe.display(), args.binary);
        mount::mount_bind(current_exe, args.binary)?;

        NEED_UMOUNT.store(true, Ordering::Release);
        info!("Daemon ready, waiting for connections...");

        loop {
            let result: anyhow::Result<()> = (|| {
                let (conn, addr) = listener.accept_unix_addr()?;
                info!("Accepted connection from: {addr:?}");

                conn.send(&ld_preload.len().to_le_bytes())?;
                conn.send_fds(ld_preload.as_bytes(), &[binary_fd.as_raw_fd()])?;

                info!("Sent preload info to client");
                Ok(())
            })();

            if let Err(err) = result {
                error!("Connection error: {err:?}");
            }
        }
    } else {
        let address = UnixSocketAddr::from_abstract(current_exe.as_os_str().as_bytes())?;
        let socket = UnixSeqpacketConn::connect_unix_addr(&address)?;

        let mut buffer = [0; size_of::<usize>()];
        socket.recv(&mut buffer)?;

        let length = usize::from_le_bytes(buffer);

        let mut data_buffer = vec![0; length];
        let mut fd_buffer = [0; 1];

        socket.recv_fds(&mut data_buffer, &mut fd_buffer)?;

        let binary_fd = unsafe { OwnedFd::from_raw_fd(fd_buffer[0]) };

        // ignore errors
        let _ = Command::new(format!("/dev/fd/{}", binary_fd.as_raw_fd()))
            .env("LD_PRELOAD", data_buffer.as_str()?)
            .args(env::args().skip(1).collect::<Vec<_>>())
            .exec();
    }

    Ok(())
}
