mod device;
mod events;
pub(crate) mod player;
mod plugin;
mod session;
mod settings;
mod shortcut;
mod volume;

pub use device::DeviceStatus;
pub use events::DomainEvent;
pub use player::{
    builtin_adapters, catalog_plugins, default_adapter, default_capabilities, is_builtin_adapter,
    normalize_capabilities, resolve_catalog, supports_capability, PlayerAdapter, PlayerTransport,
    PluginPlayer, PLAYER_CAPABILITIES,
};
pub use plugin::{ManifestTransport, PluginEventKind, PluginInfo, PluginRunInfo};
pub use session::{MediaSession, TransportState};
pub use settings::Settings;
pub use shortcut::normalize as normalize_shortcut;
pub use volume::Volume;
