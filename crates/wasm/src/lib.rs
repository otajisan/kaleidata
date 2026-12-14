//! WebAssembly bindings of `kaleidata-core`.
//!
//! Keep this boundary small: every exported function should take and return
//! plain values (or serde-serializable data) and delegate to the core.

use wasm_bindgen::prelude::wasm_bindgen;

/// Returns the version of the bundled `kaleidata-core`.
#[wasm_bindgen]
pub fn version() -> String {
    kaleidata_core::version().to_owned()
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_delegates_to_core() {
        assert_eq!(super::version(), kaleidata_core::version());
    }
}
