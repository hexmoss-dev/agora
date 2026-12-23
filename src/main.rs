use std::process::ExitCode;

use agora::{
    app::{Agora, Message, default_settings},
    backend::live::spawn_live_backend,
    model::APP_ID,
    tr,
    updates_check::run_check_updates,
};
use meridian_toolkit::prelude::*;

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::builder()
                .with_default_directive(tracing_subscriber::filter::LevelFilter::WARN.into())
                .from_env_lossy(),
        )
        .with_writer(std::io::stderr)
        .init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(pos) = args.iter().position(|arg| arg == "--flatpak-worker")
        && let Some(socket_path) = args.get(pos + 1)
    {
        return agora::backend::flatpak_worker::run_worker_on_socket(std::path::Path::new(
            socket_path,
        ));
    }
    if args.iter().any(|arg| arg == "--check-updates") {
        return run_check_updates();
    }
    #[cfg(feature = "demo")]
    let demo_mode = args.iter().any(|arg| arg == "--demo");

    let translators = tr!("translator-credits");
    let translators = if translators == "translator-credits" {
        String::new()
    } else {
        translators
    };

    let about = About::default()
        .icon(APP_ID)
        .name("Agora")
        .version(env!("CARGO_PKG_VERSION"))
        .developer("sachesi")
        .website("https://github.com/hexmoss-dev/agora")
        .issues("https://github.com/hexmoss-dev/agora/issues")
        .license("GPL-3.0-or-later")
        .copyright("© sachesi")
        .comments(tr!("about-summary"))
        .translators(translators);

    Program::new(APP_ID)
        .name(tr!("app-title"))
        .size(1040, 720)
        .min_size(360, 520)
        .about(about)
        .on_arguments(parse_cli_arguments)
        .on_open(parse_open_targets)
        .action("show-updates", Message::SelectTab(2))
        .action_with::<String>("show-app", Message::OpenAppUri)
        .run_on(move |sender, display| {
            #[cfg(feature = "demo")]
            let backend = if demo_mode {
                agora::backend::fake::spawn_fake_backend(agora::backend::fake::FakeConfig::default())
            } else {
                spawn_live_backend()
            };
            #[cfg(not(feature = "demo"))]
            let backend = spawn_live_backend();
            Agora::new(sender, Some(display.clone()), backend, default_settings())
        })
}

fn parse_cli_arguments(args: &[String]) -> Vec<Message> {
    let mut messages = Vec::new();
    for arg in args {
        if arg == "--updates" {
            messages.push(Message::SelectTab(2));
        }
    }
    messages
}

fn parse_open_targets(targets: &[OpenTarget]) -> Vec<Message> {
    let mut messages = Vec::new();
    for target in targets {
        match target {
            OpenTarget::Uri(uri) if uri.starts_with("appstream:") => {
                messages.push(Message::OpenAppUri(uri.clone()));
            }
            OpenTarget::Path(path) => {
                messages.push(Message::OpenLocalFile(path.clone()));
            }
            OpenTarget::Uri(_) => {}
        }
    }
    messages
}
