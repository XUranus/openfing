use openfing_core::model::*;
use openfing_core::scanner::Scanner;
use openfing_core::storage::Database;
use openfing_core::platform;
use openfing_core::fingerprint;
use openfing_core::network::speed::run_speed_test;
use std::ffi::{CStr, CString};
use std::net::IpAddr;
use std::os::raw::c_char;
use std::path::Path;
use std::ptr;

/// Initialize logging
#[no_mangle]
pub extern "C" fn openfing_init() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter("openfing=info")
        .try_init();
}

/// Get network interfaces as JSON
#[no_mangle]
pub extern "C" fn openfing_get_interfaces() -> *mut c_char {
    match platform::get_interfaces() {
        Ok(interfaces) => match serde_json::to_string(&interfaces) {
            Ok(json) => CString::new(json).unwrap().into_raw(),
            Err(_) => ptr::null_mut(),
        },
        Err(_) => ptr::null_mut(),
    }
}

/// Perform a network scan on the given interface
/// Returns a JSON string of discovered devices
#[no_mangle]
pub extern "C" fn openfing_scan(interface_json: *const c_char) -> *mut c_char {
    if interface_json.is_null() {
        return ptr::null_mut();
    }

    let json_str = unsafe {
        match CStr::from_ptr(interface_json).to_str() {
            Ok(s) => s,
            Err(_) => return ptr::null_mut(),
        }
    };

    let interface: NetworkInterface = match serde_json::from_str(json_str) {
        Ok(i) => i,
        Err(_) => return ptr::null_mut(),
    };

    let rt = match tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(_) => return ptr::null_mut(),
    };

    let scanner = Scanner::new(interface);
    match rt.block_on(scanner.full_scan()) {
        Ok(mut devices) => {
            fingerprint::fingerprint_all(&mut devices);
            match serde_json::to_string(&devices) {
                Ok(json) => CString::new(json).unwrap().into_raw(),
                Err(_) => ptr::null_mut(),
            }
        }
        Err(_) => ptr::null_mut(),
    }
}

/// Scan a single host
#[no_mangle]
pub extern "C" fn openfing_scan_host(
    interface_json: *const c_char,
    ip_str: *const c_char,
) -> *mut c_char {
    if interface_json.is_null() || ip_str.is_null() {
        return ptr::null_mut();
    }

    let iface_json = unsafe {
        match CStr::from_ptr(interface_json).to_str() {
            Ok(s) => s,
            Err(_) => return ptr::null_mut(),
        }
    };

    let ip_cstr = unsafe {
        match CStr::from_ptr(ip_str).to_str() {
            Ok(s) => s,
            Err(_) => return ptr::null_mut(),
        }
    };

    let interface: NetworkInterface = match serde_json::from_str(iface_json) {
        Ok(i) => i,
        Err(_) => return ptr::null_mut(),
    };

    let ip: IpAddr = match ip_cstr.parse() {
        Ok(ip) => ip,
        Err(_) => return ptr::null_mut(),
    };

    let rt = match tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(_) => return ptr::null_mut(),
    };

    let scanner = Scanner::new(interface);
    match rt.block_on(scanner.scan_host(ip)) {
        Ok(device) => match serde_json::to_string(&device) {
            Ok(json) => CString::new(json).unwrap().into_raw(),
            Err(_) => ptr::null_mut(),
        },
        Err(_) => ptr::null_mut(),
    }
}

/// Run a speed test, returns JSON result
#[no_mangle]
pub extern "C" fn openfing_speed_test() -> *mut c_char {
    let rt = match tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(_) => return ptr::null_mut(),
    };

    match rt.block_on(run_speed_test()) {
        Ok(result) => match serde_json::to_string(&result) {
            Ok(json) => CString::new(json).unwrap().into_raw(),
            Err(_) => ptr::null_mut(),
        },
        Err(_) => ptr::null_mut(),
    }
}

/// Open/create a database
#[no_mangle]
pub extern "C" fn openfing_db_open(path: *const c_char) -> *mut Database {
    if path.is_null() {
        return ptr::null_mut();
    }

    let path_str = unsafe {
        match CStr::from_ptr(path).to_str() {
            Ok(s) => s,
            Err(_) => return ptr::null_mut(),
        }
    };

    match Database::open(Path::new(path_str)) {
        Ok(db) => Box::into_raw(Box::new(db)),
        Err(_) => ptr::null_mut(),
    }
}

/// Free a string returned by the FFI
#[no_mangle]
pub extern "C" fn openfing_free_string(s: *mut c_char) {
    if !s.is_null() {
        unsafe {
            let _ = CString::from_raw(s);
        }
    }
}

/// Free a database handle
#[no_mangle]
pub extern "C" fn openfing_db_close(db: *mut Database) {
    if !db.is_null() {
        unsafe {
            let _ = Box::from_raw(db);
        }
    }
}
