//! Compositor state, surface management, multi-touch tracking, and spring physics.
//!
//! Shared across both bare-metal DRM/KMS and nested Wayland/WSLg backends.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompositorBackend {
    /// Bare-metal DRM/KMS + libinput (VMware, VirtualBox, phones)
    DrmKms,
    /// Nested Wayland / X11 / WSLg window (Windows Subsystem for OrangeOS)
    Nested,
}

impl CompositorBackend {
    pub fn from_env_or_arg(arg: Option<&str>) -> Self {
        match arg {
            Some("drm") | Some("--drm") | Some("kms") | Some("--kms") => Self::DrmKms,
            Some("nested") | Some("--nested") | Some("wslg") | Some("--wslg") => Self::Nested,
            _ => {
                if std::env::var_os("WAYLAND_DISPLAY").is_some()
                    || std::env::var_os("DISPLAY").is_some()
                {
                    Self::Nested
                } else {
                    Self::DrmKms
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ManagedSurface {
    pub id: u64,
    pub app_id: String,
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub minimized: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchPoint {
    pub id: i32,
    pub x: f64,
    pub y: f64,
}

/// Critically-damped spring step used for window minimize/maximize & gesture transitions.
#[allow(dead_code)]
pub fn spring_step(
    current: f32,
    target: f32,
    velocity: &mut f32,
    stiffness: f32,
    damping: f32,
    dt: f32,
) -> f32 {
    let force = (target - current) * stiffness;
    let accel = force - (*velocity * damping);
    *velocity += accel * dt;
    current + (*velocity * dt)
}

#[derive(Debug, Default)]
#[allow(dead_code)]
pub struct CompositorState {
    pub surfaces: Vec<ManagedSurface>,
    pub active_surface_id: Option<u64>,
    pub active_touches: Vec<TouchPoint>,
    next_id: u64,
}

#[allow(dead_code)]
impl CompositorState {
    pub fn new() -> Self {
        Self {
            surfaces: Vec::new(),
            active_surface_id: None,
            active_touches: Vec::new(),
            next_id: 1,
        }
    }

    pub fn register_surface(
        &mut self,
        app_id: impl Into<String>,
        title: impl Into<String>,
        width: u32,
        height: u32,
    ) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.surfaces.push(ManagedSurface {
            id,
            app_id: app_id.into(),
            title: title.into(),
            width,
            height,
            minimized: false,
        });
        self.active_surface_id = Some(id);
        id
    }

    pub fn minimize_active(&mut self) -> Option<u64> {
        let id = self.active_surface_id?;
        if let Some(s) = self.surfaces.iter_mut().find(|s| s.id == id) {
            s.minimized = true;
        }
        self.active_surface_id = None;
        Some(id)
    }

    pub fn touch_down(&mut self, id: i32, x: f64, y: f64) {
        self.active_touches.retain(|t| t.id != id);
        self.active_touches.push(TouchPoint { id, x, y });
    }

    pub fn touch_up(&mut self, id: i32) {
        self.active_touches.retain(|t| t.id != id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surface_lifecycle_and_minimize() {
        let mut st = CompositorState::new();
        let id = st.register_surface("org.orangeos.notes", "Citrus Notes", 393, 852);
        assert_eq!(st.active_surface_id, Some(id));
        assert_eq!(st.minimize_active(), Some(id));
        assert_eq!(st.active_surface_id, None);
        assert!(st.surfaces[0].minimized);
    }

    #[test]
    fn spring_converges_toward_target() {
        let mut pos = 0.0_f32;
        let mut vel = 0.0_f32;
        for _ in 0..120 {
            pos = spring_step(pos, 1.0, &mut vel, 260.0, 26.0, 1.0 / 60.0);
        }
        assert!((pos - 1.0).abs() < 0.01);
    }

    #[test]
    fn touch_tracking_adds_and_removes_points() {
        let mut st = CompositorState::new();
        st.touch_down(0, 120.0, 400.0);
        st.touch_down(1, 200.0, 420.0);
        assert_eq!(st.active_touches.len(), 2);
        st.touch_up(0);
        assert_eq!(st.active_touches.len(), 1);
        assert_eq!(st.active_touches[0].id, 1);
    }

    #[test]
    fn backend_accepts_double_dash_flags() {
        assert_eq!(
            CompositorBackend::from_env_or_arg(Some("--drm")),
            CompositorBackend::DrmKms
        );
        assert_eq!(
            CompositorBackend::from_env_or_arg(Some("--nested")),
            CompositorBackend::Nested
        );
    }
}
