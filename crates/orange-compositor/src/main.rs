mod state;

#[cfg(target_os = "linux")]
mod linux;

use state::CompositorBackend;

fn main() {
    let arg = std::env::args().nth(1);
    let backend = CompositorBackend::from_env_or_arg(arg.as_deref());

    #[cfg(target_os = "linux")]
    {
        if let Err(err) = linux::run_linux_compositor(backend) {
            eprintln!("[orange-compositor] fatal: {err}");
            std::process::exit(1);
        }
    }

    #[cfg(not(target_os = "linux"))]
    {
        let mut state = state::CompositorState::new();
        state.register_surface("org.orangeos.shell", "OrangeOS Shell", 412, 892);
        println!(
            "[orange-compositor] Host preview mode ({backend:?}); \
             Smithay DRM/KMS & Wayland backend targets Linux/WSL2."
        );
    }
}
