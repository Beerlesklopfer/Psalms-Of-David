// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The bits of XML and SOAP a UPnP device needs: escaping, reading the arguments of an action, writing the answer or the
//! fault.
//!
//! Control points send flat action elements (`<u:Play><InstanceID>0</InstanceID><Speed>1</Speed></u:Play>`); metadata
//! such as DIDL-Lite arrives escaped inside one argument. A small reader is enough and keeps the crate free of an XML
//! library.

/// Escapes text for an XML element or attribute.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

/// Undoes XML escaping: the five named entities and numeric character references.
pub fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';') else { break };
        let entity = &rest[1..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            e if e.starts_with("#x") || e.starts_with("#X") => u32::from_str_radix(&e[2..], 16).ok().and_then(char::from_u32),
            e if e.starts_with('#') => e[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match decoded {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// The local name of an element tag (`u:Play` → `Play`).
fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

/// A SOAP request: the action and its arguments in the order they came.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    pub name: String,
    pub args: Vec<(String, String)>,
}

impl Action {
    /// The value of an argument; `None` if the control point did not send it.
    pub fn arg(&self, name: &str) -> Option<&str> {
        self.args.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }
}

/// Reads the action out of a SOAP envelope. `soap_action` is the SOAPACTION header
/// (`"urn:schemas-upnp-org:service:AVTransport:1#Play"`); the element name in the body wins if both are there.
pub fn parse_action(body: &str, soap_action: Option<&str>) -> Option<Action> {
    let header_name = soap_action.and_then(|h| h.trim().trim_matches('"').rsplit('#').next()).map(str::to_owned);
    // The action element is the first element inside <...:Body>.
    let body_start = find_tag(body, "Body", 0)?;
    let inner = &body[body_start..];
    let (name, content) = first_element(inner)?;
    let name = local(&name).to_owned();
    let mut args = Vec::new();
    let mut rest = content.as_str();
    while let Some((arg, value, after)) = next_element(rest) {
        args.push((local(&arg).to_owned(), value));
        rest = after;
    }
    let name = if name.is_empty() { header_name? } else { name };
    Some(Action { name, args })
}

/// Index just behind the start tag `<…:local …>` at or after `from`.
fn find_tag(xml: &str, local_name: &str, from: usize) -> Option<usize> {
    let mut i = from;
    while let Some(off) = xml[i..].find('<') {
        let start = i + off + 1;
        let end = start + xml[start..].find('>')?;
        let tag = &xml[start..end];
        let tag_name = tag.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("");
        if !tag.starts_with('/') && local(tag_name) == local_name {
            return Some(end + 1);
        }
        i = end + 1;
    }
    None
}

/// The first element in `xml`: its tag name and its raw content.
fn first_element(xml: &str) -> Option<(String, String)> {
    let (name, value, _) = next_element_raw(xml)?;
    Some((name, value))
}

/// The next element in `xml` (skipping text, comments and the XML declaration): name, unescaped text, the rest after it.
fn next_element(xml: &str) -> Option<(String, String, &str)> {
    let (name, raw, rest) = next_element_raw(xml)?;
    Some((name, text_of(&raw), rest))
}

/// Text content of an element: CDATA is taken as it is, the rest is unescaped.
fn text_of(raw: &str) -> String {
    let mut out = String::new();
    let mut rest = raw;
    while let Some(i) = rest.find("<![CDATA[") {
        out.push_str(&unescape(&rest[..i]));
        let after = &rest[i + 9..];
        let Some(end) = after.find("]]>") else {
            out.push_str(after);
            return out;
        };
        out.push_str(&after[..end]);
        rest = &after[end + 3..];
    }
    out.push_str(&unescape(rest));
    out
}

fn next_element_raw(xml: &str) -> Option<(String, String, &str)> {
    let mut rest = xml;
    loop {
        let open = rest.find('<')?;
        rest = &rest[open..];
        if rest.starts_with("<?") {
            rest = &rest[rest.find("?>")? + 2..];
            continue;
        }
        if rest.starts_with("<!--") {
            rest = &rest[rest.find("-->")? + 3..];
            continue;
        }
        if rest.starts_with("</") {
            return None;
        }
        break;
    }
    let end = rest.find('>')?;
    let tag = &rest[1..end];
    let self_closing = tag.ends_with('/');
    let name = tag.trim_end_matches('/').split_whitespace().next()?.to_owned();
    let after_start = &rest[end + 1..];
    if self_closing {
        return Some((name, String::new(), after_start));
    }
    // Find the matching end tag, counting nested elements of the same name.
    let mut depth = 1;
    let mut i = 0;
    while depth > 0 {
        let off = after_start[i..].find('<')?;
        let pos = i + off;
        let piece = &after_start[pos..];
        if piece.starts_with("<![CDATA[") {
            i = pos + piece.find("]]>")? + 3;
            continue;
        }
        let close = pos + piece.find('>')?;
        let t = &after_start[pos + 1..close];
        if let Some(closing) = t.strip_prefix('/') {
            if closing.trim() == name {
                depth -= 1;
                if depth == 0 {
                    return Some((name, after_start[..pos].to_owned(), &after_start[close + 1..]));
                }
            }
        } else if !t.ends_with('/') && t.split_whitespace().next() == Some(name.as_str()) {
            depth += 1;
        }
        i = close + 1;
    }
    None
}

/// The answer to an action: `<u:{action}Response>` with the arguments in the order given.
pub fn response(service_type: &str, action: &str, args: &[(&str, String)]) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" \
         s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body>",
    );
    out.push_str(&format!("<u:{action}Response xmlns:u=\"{service_type}\">"));
    for (name, value) in args {
        out.push_str(&format!("<{name}>{}</{name}>", escape(value)));
    }
    out.push_str(&format!("</u:{action}Response></s:Body></s:Envelope>"));
    out
}

/// A UPnP error (HTTP 500): 401 Invalid Action, 402 Invalid Args, 701 Transition not available, 710 Seek mode not
/// supported, 711 Illegal seek target, 716 Resource not found, 718 Invalid InstanceID.
pub fn fault(code: u16, description: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" \
         s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><s:Fault><faultcode>s:Client</faultcode>\
         <faultstring>UPnPError</faultstring><detail><UPnPError xmlns=\"urn:schemas-upnp-org:control-1-0\">\
         <errorCode>{code}</errorCode><errorDescription>{}</errorDescription></UPnPError></detail></s:Fault></s:Body>\
         </s:Envelope>",
        escape(description)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_round_trip() {
        let s = "<DIDL-Lite xmlns=\"x\">Tom & Jerry's</DIDL-Lite>";
        assert_eq!(unescape(&escape(s)), s);
        assert_eq!(unescape("&#228;&#x00FC;&amp;&unknown;"), "äü&&unknown;");
    }

    #[test]
    fn reads_set_uri_with_escaped_didl() {
        let body = r#"<?xml version="1.0" encoding="utf-8"?>
<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/" s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/">
<s:Body><u:SetAVTransportURI xmlns:u="urn:schemas-upnp-org:service:AVTransport:1">
<InstanceID>0</InstanceID>
<CurrentURI>http://192.168.24.250:8484/a.mp3?x=1&amp;y=2</CurrentURI>
<CurrentURIMetaData>&lt;DIDL-Lite&gt;&lt;item&gt;&lt;dc:title&gt;Der Panther&lt;/dc:title&gt;&lt;/item&gt;&lt;/DIDL-Lite&gt;</CurrentURIMetaData>
</u:SetAVTransportURI></s:Body></s:Envelope>"#;
        let a = parse_action(body, Some("\"urn:schemas-upnp-org:service:AVTransport:1#SetAVTransportURI\"")).unwrap();
        assert_eq!(a.name, "SetAVTransportURI");
        assert_eq!(a.arg("InstanceID"), Some("0"));
        assert_eq!(a.arg("CurrentURI"), Some("http://192.168.24.250:8484/a.mp3?x=1&y=2"));
        assert_eq!(a.arg("CurrentURIMetaData"), Some("<DIDL-Lite><item><dc:title>Der Panther</dc:title></item></DIDL-Lite>"));
    }

    #[test]
    fn reads_cdata_empty_and_self_closing_args() {
        let body = "<s:Envelope><s:Body><u:SetNextAVTransportURI><InstanceID>0</InstanceID><NextURI/>\
                    <NextURIMetaData><![CDATA[<DIDL-Lite/>]]></NextURIMetaData></u:SetNextAVTransportURI></s:Body></s:Envelope>";
        let a = parse_action(body, None).unwrap();
        assert_eq!(a.name, "SetNextAVTransportURI");
        assert_eq!(a.arg("NextURI"), Some(""));
        assert_eq!(a.arg("NextURIMetaData"), Some("<DIDL-Lite/>"));
    }

    #[test]
    fn response_and_fault_are_escaped() {
        let r = response("urn:schemas-upnp-org:service:AVTransport:1", "GetMediaInfo", &[("CurrentURI", "a&b".into())]);
        assert!(r.contains("<u:GetMediaInfoResponse xmlns:u=\"urn:schemas-upnp-org:service:AVTransport:1\"><CurrentURI>a&amp;b</CurrentURI>"));
        assert!(fault(701, "Transition <not> available").contains("<errorCode>701</errorCode><errorDescription>Transition &lt;not&gt; available"));
    }
}
