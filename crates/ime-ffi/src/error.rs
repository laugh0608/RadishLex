use std::ffi::CString;
use std::os::raw::c_char;

use radishlex_ime_core::CoreError;
#[cfg(feature = "native-rime")]
use radishlex_ime_engine_rime::RimeEngineError;
use radishlex_ime_runtime::RuntimeError;
use radishlex_ime_userdb::UserDbError;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadishLexStatusCode {
    Ok = 0,
    InvalidArgument = 1,
    InvalidState = 2,
    EngineError = 3,
    UserDbError = 4,
    RankerError = 5,
    SyncError = 6,
    InternalError = 255,
}

#[repr(C)]
pub struct RadishLexError {
    code: RadishLexStatusCode,
    message: *mut c_char,
}

impl RadishLexError {
    pub fn new(code: RadishLexStatusCode, message: impl AsRef<str>) -> Self {
        let sanitized = message.as_ref().replace('\0', "\\0");
        let message = CString::new(sanitized)
            .expect("sanitized FFI error message must not contain interior NUL")
            .into_raw();
        Self { code, message }
    }

    pub fn code(&self) -> RadishLexStatusCode {
        self.code
    }

    pub fn message(&self) -> *const c_char {
        self.message.cast_const()
    }

    /// # Safety
    /// `error` must be null or a live `RadishLexError` pointer released exactly once.
    pub unsafe fn free(error: *mut Self) {
        if error.is_null() {
            return;
        }

        let error = Box::from_raw(error);
        if !error.message.is_null() {
            let _ = CString::from_raw(error.message);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FfiError {
    pub code: RadishLexStatusCode,
    pub message: String,
}

impl FfiError {
    pub fn new(code: RadishLexStatusCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new(RadishLexStatusCode::InvalidArgument, message)
    }

    pub fn invalid_state(message: impl Into<String>) -> Self {
        Self::new(RadishLexStatusCode::InvalidState, message)
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(RadishLexStatusCode::InternalError, message)
    }

    pub fn into_raw_error(self) -> *mut RadishLexError {
        Box::into_raw(Box::new(RadishLexError::new(self.code, self.message)))
    }
}

impl From<CoreError> for FfiError {
    fn from(error: CoreError) -> Self {
        match error {
            CoreError::EmptySchemaId => Self::invalid_argument(error.to_string()),
            CoreError::InvalidCandidateIndex { .. } => Self::invalid_argument(error.to_string()),
            CoreError::InvalidCompositionCursor { .. } => Self::internal(error.to_string()),
            CoreError::EngineFailure { .. } => {
                Self::new(RadishLexStatusCode::EngineError, error.to_string())
            }
        }
    }
}

impl From<UserDbError> for FfiError {
    fn from(error: UserDbError) -> Self {
        match error {
            UserDbError::InvalidInput { .. } => Self::invalid_argument(error.to_string()),
            UserDbError::Sqlite(_)
            | UserDbError::DatabaseFile { .. }
            | UserDbError::Io { .. }
            | UserDbError::Time(_) => {
                Self::new(RadishLexStatusCode::UserDbError, error.to_string())
            }
        }
    }
}

impl From<RuntimeError> for FfiError {
    fn from(error: RuntimeError) -> Self {
        match error {
            RuntimeError::Core(core) => Self::from(core),
            RuntimeError::InvalidInput { .. } => Self::invalid_argument(error.to_string()),
            RuntimeError::ClockFailure | RuntimeError::SelectionIdExhausted => {
                Self::internal(error.to_string())
            }
        }
    }
}

#[cfg(feature = "native-rime")]
impl From<RimeEngineError> for FfiError {
    fn from(error: RimeEngineError) -> Self {
        match error {
            RimeEngineError::MissingConfigPath { .. } | RimeEngineError::EncodingFailure { .. } => {
                Self::invalid_argument(error.to_string())
            }
            RimeEngineError::IncompatibleRuntimeConfig { .. }
            | RimeEngineError::RuntimeHasActiveSessions { .. }
            | RimeEngineError::RuntimeThreadMismatch => Self::invalid_state(error.to_string()),
            RimeEngineError::Core(core_error) => Self::from(core_error),
            RimeEngineError::NativeFeatureDisabled
            | RimeEngineError::NullApi
            | RimeEngineError::MissingApiFunction { .. }
            | RimeEngineError::NativeProbeFailed { .. }
            | RimeEngineError::FfiFailure { .. }
            | RimeEngineError::EmptyCandidateText => {
                Self::new(RadishLexStatusCode::EngineError, error.to_string())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[cfg(feature = "native-rime")]
    mod native_rime {
        use radishlex_ime_engine_rime::RimeEngineError;

        use super::super::{FfiError, RadishLexStatusCode};

        #[test]
        fn rime_config_and_encoding_errors_are_invalid_arguments() {
            let missing_path = FfiError::from(RimeEngineError::MissingConfigPath {
                field: "shared_data_dir",
            });
            assert_eq!(missing_path.code, RadishLexStatusCode::InvalidArgument);
            assert!(missing_path.message.contains("shared_data_dir"));

            let encoding = FfiError::from(RimeEngineError::EncodingFailure {
                field: "schema",
                message: "interior nul".to_owned(),
            });
            assert_eq!(encoding.code, RadishLexStatusCode::InvalidArgument);
            assert!(encoding.message.contains("schema"));
        }

        #[test]
        fn native_rime_failures_are_engine_errors() {
            let failures = [
                RimeEngineError::NullApi,
                RimeEngineError::MissingApiFunction {
                    name: "select_schema",
                },
                RimeEngineError::NativeProbeFailed {
                    message: "not found".to_owned(),
                },
                RimeEngineError::FfiFailure {
                    stage: "select_schema",
                    message: "failed to select schema missing".to_owned(),
                },
                RimeEngineError::EmptyCandidateText,
            ];

            for failure in failures {
                let error = FfiError::from(failure);
                assert_eq!(error.code, RadishLexStatusCode::EngineError);
                assert!(!error.message.is_empty());
            }
        }

        #[test]
        fn runtime_lifecycle_conflicts_are_invalid_state() {
            let error = FfiError::from(RimeEngineError::IncompatibleRuntimeConfig {
                field: "shared_data_dir",
            });

            assert_eq!(error.code, RadishLexStatusCode::InvalidState);
            assert!(error.message.contains("shared_data_dir"));

            let error = FfiError::from(RimeEngineError::RuntimeHasActiveSessions { count: 2 });
            assert_eq!(error.code, RadishLexStatusCode::InvalidState);
            assert!(error.message.contains("2 active"));

            let error = FfiError::from(RimeEngineError::RuntimeThreadMismatch);
            assert_eq!(error.code, RadishLexStatusCode::InvalidState);
            assert!(error.message.contains("thread"));
        }
    }
}
