//! Stream the catalog to a backend without requiring an NSH window.
fn main() -> Result<(), serde_json::Error> {
    serde_json::to_writer_pretty(std::io::stdout().lock(), &openui_nsh::catalog::spec())
}
