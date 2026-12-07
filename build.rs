extern crate winres;

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let mut res = winres::WindowsResource::new();
    res.set_icon("resources/app-icon.ico");
    res.set_resource_file("resources.rc");
    res.compile().expect("Failed to compile resources");
}
