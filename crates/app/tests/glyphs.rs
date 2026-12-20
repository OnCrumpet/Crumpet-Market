//! Symbols drawn as text must be ones Windows 10's own fonts have: ✕, ▾ and ▴ were
//! empty boxes there (the clear-search button, folded sections' arrows).

#[test]
fn no_symbol_windows_10_cannot_draw_is_used_in_the_interface() {
    const MISSING_ON_WINDOWS_10: [char; 3] = ['✕', '▾', '▴'];
    let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
    for entry in std::fs::read_dir(&ui).unwrap().flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "slint") {
            let text = std::fs::read_to_string(&path).unwrap();
            for (at, line) in text.lines().enumerate() {
                assert!(
                    !line.contains(MISSING_ON_WINDOWS_10),
                    "{}:{}: a symbol Windows 10 shows as an empty box",
                    path.display(),
                    at + 1
                );
            }
        }
    }
}
