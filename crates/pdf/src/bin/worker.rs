//! The PDF worker process (`quiet_pdf::worker`): a binary of its own for callers that would rather
//! not start themselves as the worker (`worker::main` says how). Its heap is capped
//! (`worker::Capped`).

#[cfg(not(target_family = "wasm"))]
#[global_allocator]
static ALLOC: quiet_pdf::worker::Capped = quiet_pdf::worker::Capped;

#[cfg(target_family = "wasm")]
fn main() {}

#[cfg(not(target_family = "wasm"))]
fn main() {
    if std::env::args().nth(1).as_deref() != Some(quiet_pdf::worker::ARG) {
        eprintln!("quiet-pdf-worker: started by Quiet to read PDF files; not meant to be run by hand");
        std::process::exit(2);
    }
    quiet_pdf::worker::main(quiet_pdf::Fonts::default());
}
