//! Secrets are named in the configuration and read from the environment.

/// Name of an environment variable. The name may be shown, its value never is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvVariable(String);

const MAX_NAME_BYTES: usize = 100;
const MAX_VALUE_BYTES: usize = 8 * 1024;

impl EnvVariable {
    /// Accepts upper case names only, so that a secret pasted in place of the name is recognized as a mistake.
    pub fn new(name: String) -> Result<Self, &'static str> {
        let is_valid = name.len() <= MAX_NAME_BYTES
            && name.starts_with(|c: char| c.is_ascii_uppercase() || c == '_')
            && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
        if is_valid {
            Ok(Self(name))
        } else {
            Err("must be the name of an environment variable, such as MY_TOKEN")
        }
    }

    pub fn name(&self) -> &str {
        &self.0
    }

    pub fn read(&self) -> Result<String, String> {
        let name = &self.0;
        let value = std::env::var_os(name).ok_or_else(|| format!("{name} is not set"))?;
        let value = value.into_string().map_err(|_| self.invalid())?;
        if value.is_empty() || value.len() > MAX_VALUE_BYTES {
            return Err(self.invalid());
        }
        Ok(value)
    }

    /// Names the variable only: its value is a secret even when it is malformed.
    pub fn invalid(&self) -> String {
        format!("{} is not valid", self.0)
    }
}
