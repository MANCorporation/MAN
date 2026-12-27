//! satchel-camera WIDTH HEIGHT: the camera's pictures on stdout, raw RGB, 15 a second.
//! It runs outside the sandbox; the app gets the pictures and never the device.
use std::ffi::{c_char, c_int, c_void, CString};

extern "C" {
    fn gst_init(argc: *mut c_int, argv: *mut c_void);
    fn gst_parse_launch(text: *const c_char, error: *mut *mut c_void) -> *mut c_void;
    fn gst_element_set_state(e: *mut c_void, state: c_int) -> c_int;
    fn gst_element_get_bus(e: *mut c_void) -> *mut c_void;
    fn gst_bus_timed_pop_filtered(bus: *mut c_void, timeout: u64, kinds: c_int) -> *mut c_void;
}
const PLAYING: c_int = 4;
const NULL: c_int = 1;
const EOS_OR_ERROR: c_int = 1 | 2;

fn main() {
    let size: Vec<u32> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let [w, h] = size[..] else { std::process::exit(2) };
    // A test may bring its own picture source.
    let source = std::env::var("SATCHEL_CAMERA_SOURCE").unwrap_or_else(|_| "v4l2src ! decodebin".into());
    let text = CString::new(format!("{source} ! videoconvert ! videoscale add-borders=true ! videorate ! video/x-raw,format=RGB,width={w},height={h},framerate=15/1,pixel-aspect-ratio=1/1 ! queue max-size-buffers=2 leaky=downstream ! fdsink fd=1 sync=false")).unwrap();
    // SAFETY: plain GStreamer calls with valid pointers, from one thread.
    unsafe {
        gst_init(std::ptr::null_mut(), std::ptr::null_mut());
        let mut error = std::ptr::null_mut();
        let p = gst_parse_launch(text.as_ptr(), &mut error);
        if p.is_null() || !error.is_null() {
            std::process::exit(1);
        }
        gst_element_set_state(p, PLAYING);
        // Until the camera is gone or the app closed its end of the pipe.
        gst_bus_timed_pop_filtered(gst_element_get_bus(p), u64::MAX, EOS_OR_ERROR);
        gst_element_set_state(p, NULL);
    }
}
