//! Print the built-in LibrarySpec for a backend prompt generator. No window needed.
fn main() -> Result<(), serde_json::Error> {
    let library = openui_nsh::Library::default();
    serde_json::to_writer_pretty(std::io::stdout().lock(), library.spec_ref())
}
