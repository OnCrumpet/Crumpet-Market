//! An install that is still under way when its window goes, as on Android.

use super::*;

fn window(dirs: &Dirs, carried: &Arc<crumpet_market::carried::Carried>) -> (AppWindow, Arc<App>) {
    let options = Options {
        demo: true,
        inline: true,
        platform: Some(Platform::preset("linux-x64-arch").unwrap()),
        shell: Some(Shell::Mobile),
        dirs: Some(dirs.clone()),
        opener: Some(Arc::new(|_| Ok(()))),
        carried: carried.clone(),
        ..Default::default()
    };
    build(&options).unwrap()
}

#[test]
fn an_app_fetched_while_the_window_is_gone_is_in_the_library_and_the_next_window_says_so() {
    init_backend();
    let dirs = dirs_in(&temp_root());
    std::fs::create_dir_all(dirs.config.join("market")).unwrap();
    std::fs::write(
        dirs.config.join("market").join("demo-settings.json"),
        r#"{"settings":{"welcomed":true,"warned_sources":["github"]}}"#,
    )
    .unwrap();
    let carried = Arc::default();
    let library = || State::load(&crumpet_market::state::Files::of(&dirs.config, "market", true)).shared.library;

    let (ui, app) = window(&dirs, &carried);
    app.open(&ui, "github:tidewave/tidewave");
    app.window_gone();
    app.install(&ui, 0);
    assert_eq!(library().len(), 1, "written down by whoever fetched it");
    assert_eq!(library()[0].name, "Tidewave");
    drop((ui, app));

    let (ui, app) = window(&dirs, &carried);
    assert!(ui.global::<Store>().get_toast().is_empty());
    app.watch_carried(&ui);
    assert_eq!(ui.global::<Store>().get_toast(), "Tidewave is in your library");
    app.open(&ui, "github:tidewave/tidewave");
    assert!(ui.global::<Store>().get_in_library());
    // Said once.
    ui.global::<Store>().invoke_dismiss_toast();
    app.watch_carried(&ui);
    assert!(ui.global::<Store>().get_toast().is_empty());
}
