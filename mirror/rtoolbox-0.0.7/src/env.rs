use std::cell::RefCell;
use std::collections::HashMap;
use std::env::VarError;
use std::ffi::OsString;

/// Abstraction over process environment access so dependents can be tested
/// with a fake implementation instead of mutating the process environment.
pub trait Env {
    /// Read an environment variable as a Unicode string.
    fn var(&self, key: &str) -> Result<String, VarError>;
    /// Read an environment variable as an OS string.
    fn var_os(&self, key: &str) -> Option<OsString>;
    /// Set an environment variable.
    ///
    /// # Safety
    ///
    /// Generic callers with `T: Env` must uphold the requirements of
    /// [`std::env::set_var`] (no other thread may concurrently access the
    /// process environment) unless they can statically guarantee the concrete
    /// implementation never touches process-global state (such as [`MockEnv`]).
    /// Implementations that do mutate process-global state, such as
    /// [`RealEnv`], rely on the caller upholding those requirements.
    unsafe fn set(&self, key: &str, value: &str);
    /// Remove an environment variable.
    ///
    /// # Safety
    ///
    /// Generic callers with `T: Env` must uphold the requirements of
    /// [`std::env::remove_var`] (no other thread may concurrently access the
    /// process environment) unless they can statically guarantee the concrete
    /// implementation never touches process-global state (such as [`MockEnv`]).
    /// Implementations that do mutate process-global state, such as
    /// [`RealEnv`], rely on the caller upholding those requirements.
    unsafe fn remove(&self, key: &str);
}

/// [`Env`] implementation backed by the real process environment.
#[derive(Debug, Default, Clone, Copy)]
pub struct RealEnv;

impl Env for RealEnv {
    fn var(&self, key: &str) -> Result<String, VarError> {
        std::env::var(key)
    }

    fn var_os(&self, key: &str) -> Option<OsString> {
        std::env::var_os(key)
    }

    unsafe fn set(&self, key: &str, value: &str) {
        // SAFETY: The caller upholds `Env::set`'s contract, including the
        // requirements of `std::env::set_var`.
        unsafe { std::env::set_var(key, value) };
    }

    unsafe fn remove(&self, key: &str) {
        // SAFETY: The caller upholds `Env::remove`'s contract, including the
        // requirements of `std::env::remove_var`.
        unsafe { std::env::remove_var(key) };
    }
}

/// [`Env`] implementation backed by an in-memory map, for tests.
#[derive(Debug, Default)]
pub struct MockEnv {
    vars: RefCell<HashMap<String, OsString>>,
}

impl MockEnv {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_var(self, key: &str, value: &str) -> Self {
        self.vars
            .borrow_mut()
            .insert(key.to_string(), OsString::from(value));
        self
    }
}

impl Env for MockEnv {
    fn var(&self, key: &str) -> Result<String, VarError> {
        match self.vars.borrow().get(key) {
            Some(value) => value.clone().into_string().map_err(VarError::NotUnicode),
            None => Err(VarError::NotPresent),
        }
    }

    fn var_os(&self, key: &str) -> Option<OsString> {
        self.vars.borrow().get(key).cloned()
    }

    unsafe fn set(&self, key: &str, value: &str) {
        self.vars
            .borrow_mut()
            .insert(key.to_string(), OsString::from(value));
    }

    unsafe fn remove(&self, key: &str) {
        self.vars.borrow_mut().remove(key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_env_reads_writes_and_removes_variables() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "env::tests::real_env_child_probe",
                "--ignored",
                "--nocapture",
            ])
            .env_remove("RTOOLBOX_ENV_TEST_CHILD")
            .output()
            .unwrap();

        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success(),
            "child probe failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        // Guard against `--exact` silently running zero tests.
        assert!(
            stdout.contains("1 passed"),
            "child probe did not run: {stdout}"
        );
    }

    #[test]
    #[ignore]
    fn real_env_child_probe() {
        const KEY: &str = "RTOOLBOX_ENV_TEST_CHILD";

        assert!(RealEnv.var_os(KEY).is_none());

        // SAFETY: No other thread accesses the process environment while the
        // call runs.
        unsafe { RealEnv.set(KEY, "value") };
        assert_eq!(RealEnv.var(KEY).unwrap(), "value");
        assert_eq!(RealEnv.var_os(KEY).unwrap(), OsString::from("value"));

        // SAFETY: No other thread accesses the process environment while the
        // call runs.
        unsafe { RealEnv.remove(KEY) };
        assert!(RealEnv.var_os(KEY).is_none());
    }
}

#[cfg(test)]
mod mock_env_tests {
    use super::*;

    #[test]
    fn mock_env_reads_writes_overwrites_and_removes_variables() {
        let env = MockEnv::new();
        assert!(matches!(env.var("MISSING"), Err(VarError::NotPresent)));
        assert_eq!(env.var_os("MISSING"), None);

        // SAFETY: `MockEnv` only mutates its own `RefCell`-backed map and does
        // not touch process-global environment state.
        unsafe { env.set("KEY", "first") };
        assert_eq!(env.var("KEY"), Ok("first".to_string()));
        assert_eq!(env.var_os("KEY"), Some(OsString::from("first")));

        // SAFETY: `MockEnv` only mutates its own `RefCell`-backed map and does
        // not touch process-global environment state.
        unsafe { env.set("KEY", "second") };
        assert_eq!(env.var("KEY"), Ok("second".to_string()));

        // SAFETY: `MockEnv` only mutates its own `RefCell`-backed map and does
        // not touch process-global environment state.
        unsafe { env.remove("KEY") };
        assert_eq!(env.var_os("KEY"), None);
        assert!(matches!(env.var("KEY"), Err(VarError::NotPresent)));
    }

    #[test]
    fn mock_env_with_var_initializes_variables() {
        let env = MockEnv::new().with_var("KEY", "value");
        assert_eq!(env.var("KEY"), Ok("value".to_string()));
    }

    #[cfg(unix)]
    #[test]
    fn mock_env_var_reports_non_unicode_values() {
        use std::os::unix::ffi::OsStringExt;

        let env = MockEnv::new();
        let non_unicode = OsString::from_vec(vec![0xff]);
        env.vars
            .borrow_mut()
            .insert("KEY".to_string(), non_unicode.clone());

        assert!(matches!(env.var("KEY"), Err(VarError::NotUnicode(_))));
        assert_eq!(env.var_os("KEY"), Some(non_unicode));
    }
}
