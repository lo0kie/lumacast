use serde::{Deserialize, Serialize};

use crate::config;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Volume(u8);

impl Volume {
    pub fn new(value: u8) -> Self {
        Self(value.min(config::MAX_VOLUME))
    }

    pub fn value(self) -> u8 {
        self.0
    }
}

impl Default for Volume {
    fn default() -> Self {
        Self(config::DEFAULT_VOLUME)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_to_max_volume() {
        assert_eq!(Volume::new(u8::MAX).value(), config::MAX_VOLUME);
        assert_eq!(Volume::new(35).value(), 35);
    }

    #[test]
    fn default_uses_configured_volume() {
        assert_eq!(Volume::default().value(), config::DEFAULT_VOLUME);
    }
}
