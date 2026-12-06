use crate::config;
use crate::domain::Settings;

use super::util::xml_escape;

/// Device description XML namespaces.
const DEVICE_NS: &str = "urn:schemas-upnp-org:device-1-0";
const DLNA_DEVICE_NS: &str = "urn:schemas-dlna-org:device-1-0";

pub fn build(settings: &Settings, udn: &str) -> String {
    let friendly_name = xml_escape(&settings.friendly_name);
    let udn = xml_escape(udn);

    let services = [
        service(
            config::AVT_SERVICE_TYPE,
            config::AVT_SERVICE_ID,
            config::AVT_SCPD_PATH,
            config::AVT_CONTROL_PATH,
            config::AVT_EVENT_PATH,
        ),
        service(
            config::RCS_SERVICE_TYPE,
            config::RCS_SERVICE_ID,
            config::RCS_SCPD_PATH,
            config::RCS_CONTROL_PATH,
            config::RCS_EVENT_PATH,
        ),
        service(
            config::CM_SERVICE_TYPE,
            config::CM_SERVICE_ID,
            config::CM_SCPD_PATH,
            config::CM_CONTROL_PATH,
            config::CM_EVENT_PATH,
        ),
    ]
    .join("");

    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<root xmlns="{device_ns}" xmlns:dlna="{dlna_ns}">
  <specVersion><major>1</major><minor>0</minor></specVersion>
  <device>
    <deviceType>{device_type}</deviceType>
    <friendlyName>{friendly_name}</friendlyName>
    <manufacturer>{app_name}</manufacturer>
    <manufacturerURL>{repository_url}</manufacturerURL>
    <modelDescription>Lightweight DLNA media renderer</modelDescription>
    <modelName>{app_name}</modelName>
    <modelNumber>{version}</modelNumber>
    <modelURL>{repository_url}</modelURL>
    <serialNumber>{udn}</serialNumber>
    <UDN>{udn}</UDN>
    <dlna:X_DLNADOC>DMR-1.50</dlna:X_DLNADOC>
    <serviceList>{services}</serviceList>
  </device>
</root>"#,
        device_ns = DEVICE_NS,
        dlna_ns = DLNA_DEVICE_NS,
        app_name = config::APP_NAME,
        repository_url = config::REPOSITORY_URL,
        device_type = config::DEVICE_TYPE,
        version = config::APP_VERSION,
    )
}

fn service(
    service_type: &str,
    service_id: &str,
    scpd_url: &str,
    control_url: &str,
    event_url: &str,
) -> String {
    format!(
        "<service><serviceType>{service_type}</serviceType><serviceId>{service_id}</serviceId><SCPDURL>{scpd_url}</SCPDURL><controlURL>{control_url}</controlURL><eventSubURL>{event_url}</eventSubURL></service>"
    )
}
