//! Choosing the graphics adapter (coding rulebook §19; PLAN §11, the adapter).
//!
//! MagPlay chooses it itself, in this order: a real GPU on Vulkan, a real GPU on GL, then
//! software rendering (Vulkan before GL). `wgpu`'s own choice would take software Vulkan over
//! a real GPU that has only GL. An adapter that cannot draw to the window is never chosen.

use magplay_core::command::event::{Backend, Drawing};
use magplay_core::error::{Error, ErrorCode};
use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

/// Names that mark a software renderer when a driver reports itself as something else.
const SOFTWARE_NAMES: [&str; 4] = ["llvmpipe", "lavapipe", "softpipe", "swrast"];

/// The adapter chosen, and how `hello` reports it.
#[derive(Debug)]
pub struct Chosen {
    /// The adapter.
    pub adapter: wgpu::Adapter,
    /// Its backend, for `hello`.
    pub backend: Backend,
    /// Whether a GPU or the CPU draws, for `hello`.
    pub drawing: Drawing,
    /// The adapter's name and driver, for the log.
    pub name: String,
}

/// Whether an adapter is a real GPU or a software renderer.
#[must_use]
pub fn drawing_of(device_type: wgpu::DeviceType, name: &str) -> Drawing {
    let name = name.to_lowercase();
    // §4 allowed: Mesa reports its software drivers as `Other`, not `Cpu`; their names are the
    // only mark, and the names are the driver's own words.
    if device_type == wgpu::DeviceType::Cpu || SOFTWARE_NAMES.iter().any(|s| name.contains(s)) {
        Drawing::Software
    } else {
        Drawing::Gpu
    }
}

/// The adapter's place in the order, lowest first; `None` for a backend MagPlay does not use.
#[must_use]
pub fn rank(backend: wgpu::Backend, drawing: Drawing) -> Option<u8> {
    match (drawing, backend) {
        (Drawing::Gpu, wgpu::Backend::Vulkan) => Some(0),
        (Drawing::Gpu, wgpu::Backend::Gl) => Some(1),
        (Drawing::Software, wgpu::Backend::Vulkan) => Some(2),
        (Drawing::Software, wgpu::Backend::Gl) => Some(3),
        _ => None,
    }
}

/// The best adapter of `instance` that can draw to `surface`.
///
/// # Errors
///
/// `no_gpu` when no Vulkan or GL adapter can draw to the window.
pub fn choose(instance: &wgpu::Instance, surface: &wgpu::Surface<'_>) -> Result<Chosen, Error> {
    let adapters = block_on(instance.enumerate_adapters(wgpu::Backends::VULKAN | wgpu::Backends::GL));
    let mut ranked = Vec::new();
    for adapter in adapters {
        let info = adapter.get_info();
        let drawing = drawing_of(info.device_type, &info.name);
        let name =
            format!("{} ({:?}, {:?}, {} {})", info.name, info.backend, info.device_type, info.driver, info.driver_info);
        let usable = adapter.is_surface_supported(surface);
        magplay_core::log_debug!(
            "adapter {name}: {}",
            if usable { "can draw to the window" } else { "cannot draw to the window" }
        );
        let backend = match info.backend {
            wgpu::Backend::Vulkan => Backend::Vulkan,
            wgpu::Backend::Gl => Backend::Gl,
            _ => continue,
        };
        if let (true, Some(place)) = (usable, rank(info.backend, drawing)) {
            ranked.push((place, Chosen { adapter, backend, drawing, name }));
        }
    }
    ranked.sort_by_key(|(place, _)| *place);
    ranked
        .into_iter()
        .next()
        .map(|(_, chosen)| chosen)
        .ok_or_else(|| Error::new(ErrorCode::NoGpu, "no Vulkan or GL adapter can draw to the window".to_string()))
}

/// The surface format for the window, from those the adapter offers for it, first wins:
/// 8-bit and not sRGB, then any not sRGB, then `offered_first` (wgpu's own choice).
///
/// Video is already gamma-encoded, so a non-sRGB surface passes the shader's values as they
/// are. 8 bits a channel, because a float surface (which Vulkan offers first on a real
/// screen) leaves it to the compositor to read the values as sRGB-encoded, and takes twice
/// the memory per frame (coding rulebook §19; a float surface showed washed-out colour).
#[must_use]
pub fn surface_format(offered: &[wgpu::TextureFormat], offered_first: wgpu::TextureFormat) -> wgpu::TextureFormat {
    let not_srgb = |f: &&wgpu::TextureFormat| f.remove_srgb_suffix() == **f;
    let eight_bit =
        |f: &&wgpu::TextureFormat| matches!(f, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm);
    offered
        .iter()
        .find(|f| eight_bit(f) && not_srgb(f))
        .or_else(|| offered.iter().find(not_srgb))
        .copied()
        .unwrap_or(offered_first)
}

/// Runs a `wgpu` future to its end on this thread. On Vulkan and GL they are ready at once;
/// the loop only yields until they are.
pub fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return output;
        }
        std::thread::yield_now();
    }
}

/// How MagPlay asks `wgpu` for the graphics of `display`: Vulkan or GL, and no driver
/// debugging, in a debug build as in a release build. `wgpu` 31.0.1 would turn it on in a debug
/// build, and its listener for EGL's messages reads a name that Mesa leaves out when EGL
/// cannot start: MagPlay then crashed where there was no graphics card to use.
///
/// The environment has the last word: `WGPU_BACKEND=gl` (or `vulkan`) holds MagPlay to one
/// backend, for measurements, and `WGPU_VALIDATION=1` turns the debugging on.
#[must_use]
pub fn instance_of(display: Box<dyn wgpu::wgt::WgpuHasDisplayHandle>) -> wgpu::InstanceDescriptor {
    let mut descriptor = wgpu::InstanceDescriptor::new_with_display_handle(display);
    descriptor.backends = wgpu::Backends::VULKAN | wgpu::Backends::GL;
    descriptor.flags = without_driver_debugging(descriptor.flags);
    descriptor.with_env()
}

fn without_driver_debugging(flags: wgpu::InstanceFlags) -> wgpu::InstanceFlags {
    flags.difference(wgpu::InstanceFlags::VALIDATION | wgpu::InstanceFlags::DEBUG)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_is_gpu_vulkan_gpu_gl_software_vulkan_software_gl() {
        let mut all = [
            (wgpu::Backend::Gl, Drawing::Software),
            (wgpu::Backend::Vulkan, Drawing::Software),
            (wgpu::Backend::Gl, Drawing::Gpu),
            (wgpu::Backend::Vulkan, Drawing::Gpu),
        ];
        all.sort_by_key(|(backend, drawing)| rank(*backend, *drawing));
        assert_eq!(
            all,
            [
                (wgpu::Backend::Vulkan, Drawing::Gpu),
                (wgpu::Backend::Gl, Drawing::Gpu),
                (wgpu::Backend::Vulkan, Drawing::Software),
                (wgpu::Backend::Gl, Drawing::Software),
            ]
        );
    }

    #[test]
    fn a_real_gpu_on_gl_comes_before_software_vulkan() {
        // The case wgpu's own choice gets wrong (PLAN §11): the T530's Intel GPU has GL only.
        assert!(rank(wgpu::Backend::Gl, Drawing::Gpu) < rank(wgpu::Backend::Vulkan, Drawing::Software));
    }

    #[test]
    fn other_backends_are_never_chosen() {
        assert_eq!(rank(wgpu::Backend::Noop, Drawing::Gpu), None);
    }

    #[test]
    fn an_8_bit_surface_is_chosen_over_a_float_one_vulkan_offers_first() {
        use wgpu::TextureFormat::{Bgra8Unorm, Bgra8UnormSrgb, Rgba16Float, Rgba8Unorm};
        // What Intel's anv offers on a real screen.
        assert_eq!(surface_format(&[Rgba16Float, Bgra8Unorm, Bgra8UnormSrgb], Rgba16Float), Bgra8Unorm);
        assert_eq!(surface_format(&[Bgra8UnormSrgb, Rgba8Unorm], Bgra8UnormSrgb), Rgba8Unorm);
        // Only sRGB and float offered: not sRGB wins; only sRGB: wgpu's choice stands.
        assert_eq!(surface_format(&[Bgra8UnormSrgb, Rgba16Float], Bgra8UnormSrgb), Rgba16Float);
        assert_eq!(surface_format(&[Bgra8UnormSrgb], Bgra8UnormSrgb), Bgra8UnormSrgb);
    }

    #[test]
    fn software_renderers_are_known_by_type_or_name() {
        assert_eq!(drawing_of(wgpu::DeviceType::Cpu, "anything"), Drawing::Software);
        assert_eq!(drawing_of(wgpu::DeviceType::Other, "llvmpipe (LLVM 22.1.2, 256 bits)"), Drawing::Software);
        assert_eq!(drawing_of(wgpu::DeviceType::IntegratedGpu, "AMD Radeon 780M (RADV PHOENIX)"), Drawing::Gpu);
        assert_eq!(drawing_of(wgpu::DeviceType::Other, "Mesa Intel(R) HD Graphics 4000 (IVB GT2)"), Drawing::Gpu);
    }

    #[test]
    fn a_debug_build_asks_for_no_driver_debugging_either() {
        // wgpu's own choice follows the build; with it, EGL failing to start is a crash.
        let flags = without_driver_debugging(wgpu::InstanceFlags::debugging());
        assert!(!flags.intersects(wgpu::InstanceFlags::VALIDATION | wgpu::InstanceFlags::DEBUG), "{flags:?}");
    }
}
