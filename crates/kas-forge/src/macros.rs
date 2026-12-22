//! Macros shared by the two client types.

/// Adds the strict and loopback constructors to a client type with an `http: Http` field.
macro_rules! client_constructors {
    ($client:ident) => {
        impl $client {
            /// Client that only talks to https hosts.
            ///
            /// # Errors
            /// Returns [`kas_app::AppError::Runtime`] when the HTTP stack cannot start.
            pub fn new() -> kas_app::AppResult<Self> {
                Ok(Self {
                    http: crate::http::Http::new(false)?,
                })
            }

            /// Client that also accepts a plain-http loopback API base, for local mock servers.
            ///
            /// # Errors
            /// Returns [`kas_app::AppError::Runtime`] when the HTTP stack cannot start.
            pub fn for_loopback_tests() -> kas_app::AppResult<Self> {
                Ok(Self {
                    http: crate::http::Http::new(true)?,
                })
            }
        }
    };
}
