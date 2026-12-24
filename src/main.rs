//! `hale-center [status | updates | look | memo | history | help]` opens the window on one of its pages.

use hale_center::{
    app::{Center, Page},
    looks::Looks,
    work::Computer,
};
use hale_ui::{Lang, Options, wayland};
use std::process::ExitCode;

const HELP: &str = "\
hale-center [PAGE]
Hale Center: the computer, its versions, its look and what the assistant may do.
    PAGE        status (the usual one), updates, look, memo, history or help
    --help      this text
    --version   the version of this program";

fn main() -> ExitCode {
    let mut page = Page::default();
    for arg in std::env::args_os().skip(1) {
        let arg = arg.to_string_lossy();
        match (&*arg, Page::from_code(&arg)) {
            ("--help" | "-h", _) => {
                println!("{HELP}");
                return ExitCode::SUCCESS;
            }
            ("--version", _) => {
                println!("hale-center {}", option_env!("HALE_VERSION").unwrap_or(env!("CARGO_PKG_VERSION")));
                return ExitCode::SUCCESS;
            }
            (_, Some(p)) => page = p,
            _ => {
                eprintln!("hale-center: there is no page {arg:?}\n{HELP}");
                return ExitCode::from(64);
            }
        }
    }
    let Looks { mood, still } = Looks::now();
    let options = Options { lang: Lang::detect(), mood, still };
    let window = wayland::Surface::Window {
        title: if options.lang == Lang::Tr { "Hale Merkezi" } else { "Hale Center" }.to_owned(),
        app_id: "org.halelinux.center".to_owned(),
        size: (1000, 720),
        smallest: (760, 520),
    };
    match wayland::run(Center::new(Box::<Computer>::default(), page), options, window) {
        Ok(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
        Err(e) => {
            eprintln!("hale-center: {e}");
            ExitCode::FAILURE
        }
    }
}
