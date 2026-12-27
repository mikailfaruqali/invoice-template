mod assets;
mod cli;
mod compose;
mod geometry;
mod html;
mod job;
mod render;

use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
    process::ExitCode,
};

use cli::Config;
use job::{Job, Parts};

const VERSION: &str = match option_env!("INVOICE_PDF_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("invoice-pdf: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let cfg = Config::parse(std::env::args().skip(1)).map_err(|error| format!("{error}\nRun invoice-pdf --help for the options."))?;
    if cfg.help {
        print!("{}", cli::USAGE);
        return Ok(());
    }
    if cfg.version {
        println!("invoice-pdf {VERSION}");
        return Ok(());
    }
    if cfg.detect_chrome {
        println!("not needed");
        return Ok(());
    }

    let parts = Parts {
        content: read_html(&cfg.content)?,
        header: read_html(&cfg.header)?,
        footer: read_html(&cfg.footer)?,
        page_number: read_html(&cfg.page_number)?,
        watermark: read_html(&cfg.watermark)?,
    };
    if parts.content.is_empty() {
        return Err("content HTML is empty".into());
    }

    write_pdf(&cfg.output, &Job::new(&cfg, parts).run()?)
}

fn read_html(path: &str) -> Result<String, String> {
    let mut bytes = Vec::new();
    match path {
        "" => Ok(0),
        "-" => io::stdin().read_to_end(&mut bytes),
        path => fs::File::open(path).and_then(|mut file| file.read_to_end(&mut bytes)),
    }
    .map_err(|error| format!("failed to read '{path}': {error}"))?;
    Ok(String::from_utf8_lossy(&bytes).trim_start_matches('\u{feff}').to_string())
}

fn write_pdf(path: &str, pdf: &[u8]) -> Result<(), String> {
    if path == "-" {
        let mut stdout = io::stdout().lock();
        return stdout.write_all(pdf).and_then(|()| stdout.flush()).map_err(|error| format!("failed to write PDF to stdout: {error}"));
    }

    if let Some(directory) = Path::new(path).parent().filter(|directory| !directory.as_os_str().is_empty()) {
        fs::create_dir_all(directory).map_err(|error| format!("failed to create output directory '{}': {error}", directory.display()))?;
    }
    fs::write(path, pdf).map_err(|error| format!("failed to write '{path}': {error}"))
}
