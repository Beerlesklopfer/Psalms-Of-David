// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The device description and the three service descriptions (SCPD) of a UPnP MediaRenderer:1.

use crate::soap::escape;

pub const DEVICE_TYPE: &str = "urn:schemas-upnp-org:device:MediaRenderer:1";
pub const AV_TRANSPORT: &str = "urn:schemas-upnp-org:service:AVTransport:1";
pub const RENDERING_CONTROL: &str = "urn:schemas-upnp-org:service:RenderingControl:1";
pub const CONNECTION_MANAGER: &str = "urn:schemas-upnp-org:service:ConnectionManager:1";

/// A service of the device: type, id and the path its URLs start with.
pub struct Service {
    pub service_type: &'static str,
    pub id: &'static str,
    pub path: &'static str,
}

pub const SERVICES: [Service; 3] = [
    Service { service_type: AV_TRANSPORT, id: "urn:upnp-org:serviceId:AVTransport", path: "/AVTransport" },
    Service { service_type: RENDERING_CONTROL, id: "urn:upnp-org:serviceId:RenderingControl", path: "/RenderingControl" },
    Service { service_type: CONNECTION_MANAGER, id: "urn:upnp-org:serviceId:ConnectionManager", path: "/ConnectionManager" },
];

/// The service whose control or event URL starts with `path` (`/AVTransport/control` → AVTransport).
pub fn service_for(path: &str) -> Option<&'static Service> {
    SERVICES.iter().find(|s| path.starts_with(s.path) && path[s.path.len()..].starts_with('/'))
}

/// The device description served at `/description.xml`.
pub fn device(friendly_name: &str, udn: &str) -> String {
    let mut services = String::new();
    for s in &SERVICES {
        services.push_str(&format!(
            "<service><serviceType>{}</serviceType><serviceId>{}</serviceId><SCPDURL>{p}/scpd.xml</SCPDURL>\
             <controlURL>{p}/control</controlURL><eventSubURL>{p}/event</eventSubURL></service>",
            s.service_type,
            s.id,
            p = s.path
        ));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<root xmlns=\"urn:schemas-upnp-org:device-1-0\" \
         xmlns:dlna=\"urn:schemas-dlna-org:device-1-0\"><specVersion><major>1</major><minor>0</minor></specVersion>\
         <device><deviceType>{DEVICE_TYPE}</deviceType><friendlyName>{}</friendlyName>\
         <manufacturer>Psalms of David</manufacturer><manufacturerURL>https://github.com/Beerlesklopfer/Psalms-Of-David</manufacturerURL>\
         <modelDescription>The Abraham Box: music from phones and other control points</modelDescription>\
         <modelName>Psalm Renderer</modelName><modelNumber>{}</modelNumber><UDN>{}</UDN>\
         <dlna:X_DLNADOC>DMR-1.50</dlna:X_DLNADOC><serviceList>{services}</serviceList></device></root>",
        escape(friendly_name),
        env!("CARGO_PKG_VERSION"),
        escape(udn)
    )
}

/// One argument of an action: name, direction (`in`/`out`), related state variable.
type Arg = (&'static str, &'static str, &'static str);
/// A state variable: name, data type, whether it is evented, allowed values.
type Var = (&'static str, &'static str, bool, &'static [&'static str]);

fn scpd(actions: &[(&str, &[Arg])], vars: &[Var]) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<scpd xmlns=\"urn:schemas-upnp-org:service-1-0\">\
         <specVersion><major>1</major><minor>0</minor></specVersion><actionList>",
    );
    for (name, args) in actions {
        out.push_str(&format!("<action><name>{name}</name>"));
        if !args.is_empty() {
            out.push_str("<argumentList>");
            for (arg, dir, var) in args.iter() {
                out.push_str(&format!(
                    "<argument><name>{arg}</name><direction>{dir}</direction><relatedStateVariable>{var}</relatedStateVariable></argument>"
                ));
            }
            out.push_str("</argumentList>");
        }
        out.push_str("</action>");
    }
    out.push_str("</actionList><serviceStateTable>");
    for (name, data_type, evented, allowed) in vars {
        out.push_str(&format!(
            "<stateVariable sendEvents=\"{}\"><name>{name}</name><dataType>{data_type}</dataType>",
            if *evented { "yes" } else { "no" }
        ));
        if *name == "Volume" {
            out.push_str("<allowedValueRange><minimum>0</minimum><maximum>100</maximum><step>1</step></allowedValueRange>");
        }
        if !allowed.is_empty() {
            out.push_str("<allowedValueList>");
            for v in allowed.iter() {
                out.push_str(&format!("<allowedValue>{v}</allowedValue>"));
            }
            out.push_str("</allowedValueList>");
        }
        out.push_str("</stateVariable>");
    }
    out.push_str("</serviceStateTable></scpd>");
    out
}

const ID: Arg = ("InstanceID", "in", "A_ARG_TYPE_InstanceID");

/// SCPD of AVTransport:1.
pub fn av_transport() -> String {
    scpd(
        &[
            ("SetAVTransportURI", &[ID, ("CurrentURI", "in", "AVTransportURI"), ("CurrentURIMetaData", "in", "AVTransportURIMetaData")]),
            ("SetNextAVTransportURI", &[ID, ("NextURI", "in", "NextAVTransportURI"), ("NextURIMetaData", "in", "NextAVTransportURIMetaData")]),
            (
                "GetMediaInfo",
                &[
                    ID,
                    ("NrTracks", "out", "NumberOfTracks"),
                    ("MediaDuration", "out", "CurrentMediaDuration"),
                    ("CurrentURI", "out", "AVTransportURI"),
                    ("CurrentURIMetaData", "out", "AVTransportURIMetaData"),
                    ("NextURI", "out", "NextAVTransportURI"),
                    ("NextURIMetaData", "out", "NextAVTransportURIMetaData"),
                    ("PlayMedium", "out", "PlaybackStorageMedium"),
                    ("RecordMedium", "out", "RecordStorageMedium"),
                    ("WriteStatus", "out", "RecordMediumWriteStatus"),
                ],
            ),
            (
                "GetTransportInfo",
                &[ID, ("CurrentTransportState", "out", "TransportState"), ("CurrentTransportStatus", "out", "TransportStatus"), ("CurrentSpeed", "out", "TransportPlaySpeed")],
            ),
            (
                "GetPositionInfo",
                &[
                    ID,
                    ("Track", "out", "CurrentTrack"),
                    ("TrackDuration", "out", "CurrentTrackDuration"),
                    ("TrackMetaData", "out", "CurrentTrackMetaData"),
                    ("TrackURI", "out", "CurrentTrackURI"),
                    ("RelTime", "out", "RelativeTimePosition"),
                    ("AbsTime", "out", "AbsoluteTimePosition"),
                    ("RelCount", "out", "RelativeCounterPosition"),
                    ("AbsCount", "out", "AbsoluteCounterPosition"),
                ],
            ),
            (
                "GetDeviceCapabilities",
                &[ID, ("PlayMedia", "out", "PossiblePlaybackStorageMedia"), ("RecMedia", "out", "PossibleRecordStorageMedia"), ("RecQualityModes", "out", "PossibleRecordQualityModes")],
            ),
            ("GetTransportSettings", &[ID, ("PlayMode", "out", "CurrentPlayMode"), ("RecQualityMode", "out", "CurrentRecordQualityMode")]),
            ("Stop", &[ID]),
            ("Play", &[ID, ("Speed", "in", "TransportPlaySpeed")]),
            ("Pause", &[ID]),
            ("Seek", &[ID, ("Unit", "in", "A_ARG_TYPE_SeekMode"), ("Target", "in", "A_ARG_TYPE_SeekTarget")]),
            ("Next", &[ID]),
            ("Previous", &[ID]),
            ("GetCurrentTransportActions", &[ID, ("Actions", "out", "CurrentTransportActions")]),
        ],
        &[
            ("TransportState", "string", false, &["STOPPED", "PLAYING", "PAUSED_PLAYBACK", "TRANSITIONING", "NO_MEDIA_PRESENT"]),
            ("TransportStatus", "string", false, &["OK", "ERROR_OCCURRED"]),
            ("PlaybackStorageMedium", "string", false, &["NONE", "NETWORK"]),
            ("RecordStorageMedium", "string", false, &["NOT_IMPLEMENTED"]),
            ("PossiblePlaybackStorageMedia", "string", false, &[]),
            ("PossibleRecordStorageMedia", "string", false, &[]),
            ("CurrentPlayMode", "string", false, &["NORMAL"]),
            ("TransportPlaySpeed", "string", false, &["1"]),
            ("RecordMediumWriteStatus", "string", false, &["NOT_IMPLEMENTED"]),
            ("CurrentRecordQualityMode", "string", false, &["NOT_IMPLEMENTED"]),
            ("PossibleRecordQualityModes", "string", false, &[]),
            ("NumberOfTracks", "ui4", false, &[]),
            ("CurrentTrack", "ui4", false, &[]),
            ("CurrentTrackDuration", "string", false, &[]),
            ("CurrentMediaDuration", "string", false, &[]),
            ("CurrentTrackMetaData", "string", false, &[]),
            ("CurrentTrackURI", "string", false, &[]),
            ("AVTransportURI", "string", false, &[]),
            ("AVTransportURIMetaData", "string", false, &[]),
            ("NextAVTransportURI", "string", false, &[]),
            ("NextAVTransportURIMetaData", "string", false, &[]),
            ("RelativeTimePosition", "string", false, &[]),
            ("AbsoluteTimePosition", "string", false, &[]),
            ("RelativeCounterPosition", "i4", false, &[]),
            ("AbsoluteCounterPosition", "i4", false, &[]),
            ("CurrentTransportActions", "string", false, &[]),
            ("LastChange", "string", true, &[]),
            ("A_ARG_TYPE_SeekMode", "string", false, &["REL_TIME", "ABS_TIME", "TRACK_NR"]),
            ("A_ARG_TYPE_SeekTarget", "string", false, &[]),
            ("A_ARG_TYPE_InstanceID", "ui4", false, &[]),
        ],
    )
}

/// SCPD of RenderingControl:1 (only what a phone uses: volume and mute of the master channel).
pub fn rendering_control() -> String {
    const CH: Arg = ("Channel", "in", "A_ARG_TYPE_Channel");
    scpd(
        &[
            ("ListPresets", &[ID, ("CurrentPresetNameList", "out", "PresetNameList")]),
            ("SelectPreset", &[ID, ("PresetName", "in", "A_ARG_TYPE_PresetName")]),
            ("GetMute", &[ID, CH, ("CurrentMute", "out", "Mute")]),
            ("SetMute", &[ID, CH, ("DesiredMute", "in", "Mute")]),
            ("GetVolume", &[ID, CH, ("CurrentVolume", "out", "Volume")]),
            ("SetVolume", &[ID, CH, ("DesiredVolume", "in", "Volume")]),
        ],
        &[
            ("LastChange", "string", true, &[]),
            ("PresetNameList", "string", false, &[]),
            ("Mute", "boolean", false, &[]),
            ("Volume", "ui2", false, &[]),
            ("A_ARG_TYPE_Channel", "string", false, &["Master"]),
            ("A_ARG_TYPE_InstanceID", "ui4", false, &[]),
            ("A_ARG_TYPE_PresetName", "string", false, &["FactoryDefaults"]),
        ],
    )
}

/// SCPD of ConnectionManager:1.
pub fn connection_manager() -> String {
    scpd(
        &[
            ("GetProtocolInfo", &[("Source", "out", "SourceProtocolInfo"), ("Sink", "out", "SinkProtocolInfo")]),
            ("GetCurrentConnectionIDs", &[("ConnectionIDs", "out", "CurrentConnectionIDs")]),
            (
                "GetCurrentConnectionInfo",
                &[
                    ("ConnectionID", "in", "A_ARG_TYPE_ConnectionID"),
                    ("RcsID", "out", "A_ARG_TYPE_RcsID"),
                    ("AVTransportID", "out", "A_ARG_TYPE_AVTransportID"),
                    ("ProtocolInfo", "out", "A_ARG_TYPE_ProtocolInfo"),
                    ("PeerConnectionManager", "out", "A_ARG_TYPE_ConnectionManager"),
                    ("PeerConnectionID", "out", "A_ARG_TYPE_ConnectionID"),
                    ("Direction", "out", "A_ARG_TYPE_Direction"),
                    ("Status", "out", "A_ARG_TYPE_ConnectionStatus"),
                ],
            ),
        ],
        &[
            ("SourceProtocolInfo", "string", true, &[]),
            ("SinkProtocolInfo", "string", true, &[]),
            ("CurrentConnectionIDs", "string", true, &[]),
            ("A_ARG_TYPE_ConnectionStatus", "string", false, &["OK", "ContentFormatMismatch", "InsufficientBandwidth", "UnreliableChannel", "Unknown"]),
            ("A_ARG_TYPE_ConnectionManager", "string", false, &[]),
            ("A_ARG_TYPE_Direction", "string", false, &["Input", "Output"]),
            ("A_ARG_TYPE_ProtocolInfo", "string", false, &[]),
            ("A_ARG_TYPE_ConnectionID", "i4", false, &[]),
            ("A_ARG_TYPE_AVTransportID", "i4", false, &[]),
            ("A_ARG_TYPE_RcsID", "i4", false, &[]),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_related_variable_exists() {
        for doc in [av_transport(), rendering_control(), connection_manager()] {
            let mut rest = doc.as_str();
            while let Some(i) = rest.find("<relatedStateVariable>") {
                let after = &rest[i + 22..];
                let name = &after[..after.find('<').unwrap()];
                assert!(doc.contains(&format!("<name>{name}</name><dataType>")), "{name} has no state variable");
                rest = after;
            }
        }
    }

    #[test]
    fn device_lists_three_services() {
        let d = device("Abraham <Box>", "uuid:1");
        assert_eq!(d.matches("<service>").count(), 3);
        assert!(d.contains("<friendlyName>Abraham &lt;Box&gt;</friendlyName>"));
        assert!(service_for("/AVTransport/control").is_some());
        assert!(service_for("/AVTransportX/control").is_none());
    }
}
