use crate::engine::build_http_client;
use serde::{Deserialize, Serialize};
use std::net::UdpSocket;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct NetworkInfo {
    pub interface_type: String,
    pub interface_name: Option<String>,
    pub adapter_description: Option<String>,
    pub link_speed: Option<String>,
    pub local_ip: Option<String>,
    pub public_ip: Option<String>,
    pub isp: Option<String>,
    pub asn: Option<String>,
    pub location: Option<String>,
    pub dns_lookup_ms: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct CloudflareMeta {
    #[serde(rename = "clientIp")]
    client_ip: Option<String>,
    asn: Option<u64>,
    #[serde(rename = "asOrganization")]
    as_organization: Option<String>,
    city: Option<String>,
    country: Option<String>,
}

#[derive(Debug, Deserialize)]
struct IpInfoResp {
    ip: Option<String>,
    city: Option<String>,
    country: Option<String>,
    org: Option<String>,
}

#[derive(Debug, Deserialize)]
struct WinNicJson {
    name: Option<String>,
    description: Option<String>,
    #[serde(rename = "linkSpeed")]
    link_speed: Option<String>,
    #[serde(rename = "mediaType")]
    media_type: Option<String>,
}

#[derive(Debug, Default)]
struct LocalInterfaceInfo {
    interface_type: String,
    interface_name: Option<String>,
    adapter_description: Option<String>,
    link_speed: Option<String>,
    local_ip: Option<String>,
}

#[derive(Debug, Default)]
struct ExternalNetInfo {
    public_ip: Option<String>,
    isp: Option<String>,
    asn: Option<String>,
    location: Option<String>,
}

fn detect_local_ipv4() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("1.1.1.1:80").ok()?;
    Some(socket.local_addr().ok()?.ip().to_string())
}

pub fn classify_interface_type(
    media_type: Option<&str>,
    name: Option<&str>,
    description: Option<&str>,
) -> String {
    let combined = format!(
        "{} {} {}",
        media_type.unwrap_or(""),
        name.unwrap_or(""),
        description.unwrap_or("")
    )
    .to_lowercase();

    if combined.contains("802.11")
        || combined.contains("wi-fi")
        || combined.contains("wifi")
        || combined.contains("wireless")
        || combined.contains("wlan")
    {
        return "Wi-Fi".to_string();
    }

    if combined.contains("wireguard")
        || combined.contains("tailscale")
        || combined.contains("vpn")
        || combined.contains("wintun")
        || combined.contains("tap-windows")
        || combined.contains("hyper-v")
        || combined.contains("vethernet")
    {
        return "Virtual/VPN".to_string();
    }

    if combined.contains("802.3")
        || combined.contains("ethernet")
        || combined.contains("gigabit")
        || combined.contains("gbe")
        || combined.contains("lan")
    {
        return "Ethernet".to_string();
    }

    "Unknown".to_string()
}

fn clean_opt(val: Option<String>) -> Option<String> {
    val.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

#[cfg(target_os = "windows")]
fn detect_local_interface_sync() -> LocalInterfaceInfo {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let local_ip = detect_local_ipv4();

    let ps_script = concat!(
        "$idx = $null; ",
        "if ($env:HOWFAST_LOCAL_IP) { ",
        "  $a = Get-NetIPAddress -IPAddress $env:HOWFAST_LOCAL_IP -AddressFamily IPv4 -ErrorAction SilentlyContinue | Select-Object -First 1; ",
        "  if ($a) { $idx = $a.InterfaceIndex } ",
        "}; ",
        "if (-not $idx) { ",
        "  $r = Get-NetRoute -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue | Sort-Object RouteMetric | Select-Object -First 1; ",
        "  if ($r) { $idx = $r.ifIndex } ",
        "}; ",
        "if ($idx) { ",
        "  $n = Get-NetAdapter -InterfaceIndex $idx -ErrorAction SilentlyContinue | Select-Object -First 1; ",
        "  if ($n) { ",
        "    [PSCustomObject]@{ name=[string]$n.Name; description=[string]$n.InterfaceDescription; linkSpeed=[string]$n.LinkSpeed; mediaType=[string]$n.PhysicalMediaType } | ConvertTo-Json -Compress ",
        "  } ",
        "}"
    );

    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", ps_script])
        .creation_flags(CREATE_NO_WINDOW);

    if let Some(ref ip) = local_ip {
        cmd.env("HOWFAST_LOCAL_IP", ip);
    }

    if let Ok(output) = cmd.output() {
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if let Ok(nic) = serde_json::from_str::<WinNicJson>(&stdout) {
                let interface_name = clean_opt(nic.name);
                let adapter_description = clean_opt(nic.description);
                let link_speed = clean_opt(nic.link_speed);
                let media_type = clean_opt(nic.media_type);

                let interface_type = classify_interface_type(
                    media_type.as_deref(),
                    interface_name.as_deref(),
                    adapter_description.as_deref(),
                );

                return LocalInterfaceInfo {
                    interface_type,
                    interface_name,
                    adapter_description,
                    link_speed,
                    local_ip,
                };
            }
        }
    }

    LocalInterfaceInfo {
        interface_type: "Unknown".to_string(),
        local_ip,
        ..Default::default()
    }
}

#[cfg(not(target_os = "windows"))]
fn detect_local_interface_sync() -> LocalInterfaceInfo {
    LocalInterfaceInfo {
        interface_type: "Unknown".to_string(),
        local_ip: detect_local_ipv4(),
        ..Default::default()
    }
}

async fn measure_dns_lookup_ms() -> Option<f64> {
    let t0 = Instant::now();
    let res = tokio::time::timeout(
        Duration::from_secs(3),
        tokio::net::lookup_host("locate.measurementlab.net:443"),
    )
    .await;

    match res {
        Ok(Ok(mut addrs)) => {
            if addrs.next().is_some() {
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                Some((ms * 10.0).round() / 10.0)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn parse_ipinfo_org(org: &str) -> (Option<String>, Option<String>) {
    let trimmed = org.trim();
    if trimmed.is_empty() {
        return (None, None);
    }
    if let Some((first, rest)) = trimmed.split_once(' ') {
        if first.starts_with("AS") && first[2..].chars().all(|c| c.is_ascii_digit()) {
            return (Some(first.to_string()), clean_opt(Some(rest.to_string())));
        }
    }
    (None, Some(trimmed.to_string()))
}

fn format_location(city: Option<String>, country: Option<String>) -> Option<String> {
    match (clean_opt(city), clean_opt(country)) {
        (Some(c), Some(co)) => Some(format!("{}, {}", c, co)),
        (Some(c), None) => Some(c),
        (None, Some(co)) => Some(co),
        (None, None) => None,
    }
}

async fn fetch_external_info() -> ExternalNetInfo {
    let client = match build_http_client(5) {
        Ok(c) => c,
        Err(_) => return ExternalNetInfo::default(),
    };

    // Primary: Cloudflare Speed Meta (fast global Anycast, HTTPS, structured ASN/ISP)
    if let Ok(resp) = client.get("https://speed.cloudflare.com/meta").send().await {
        if resp.status().is_success() {
            if let Ok(meta) = resp.json::<CloudflareMeta>().await {
                return ExternalNetInfo {
                    public_ip: clean_opt(meta.client_ip),
                    isp: clean_opt(meta.as_organization),
                    asn: meta.asn.map(|n| format!("AS{}", n)),
                    location: format_location(meta.city, meta.country),
                };
            }
        }
    }

    // Fallback: ipinfo.io
    if let Ok(resp) = client.get("https://ipinfo.io/json").send().await {
        if resp.status().is_success() {
            if let Ok(info) = resp.json::<IpInfoResp>().await {
                let (asn, isp) = info
                    .org
                    .as_deref()
                    .map(parse_ipinfo_org)
                    .unwrap_or((None, None));
                return ExternalNetInfo {
                    public_ip: clean_opt(info.ip),
                    isp,
                    asn,
                    location: format_location(info.city, info.country),
                };
            }
        }
    }

    ExternalNetInfo::default()
}

pub async fn collect_network_info() -> NetworkInfo {
    let local_task = tokio::task::spawn_blocking(detect_local_interface_sync);
    let dns_task = measure_dns_lookup_ms();
    let ext_task = fetch_external_info();

    let (local_res, dns_lookup_ms, ext) = tokio::join!(local_task, dns_task, ext_task);
    let local = local_res.unwrap_or_default();

    NetworkInfo {
        interface_type: local.interface_type,
        interface_name: local.interface_name,
        adapter_description: local.adapter_description,
        link_speed: local.link_speed,
        local_ip: local.local_ip,
        public_ip: ext.public_ip,
        isp: ext.isp,
        asn: ext.asn,
        location: ext.location,
        dns_lookup_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classify_interface_type() {
        assert_eq!(
            classify_interface_type(Some("802.3"), Some("Ethernet"), Some("Intel(R) I219-V")),
            "Ethernet"
        );
        assert_eq!(
            classify_interface_type(
                Some("Native 802.11"),
                Some("Wi-Fi"),
                Some("Intel(R) Wireless-AC 9260")
            ),
            "Wi-Fi"
        );
        assert_eq!(
            classify_interface_type(None, Some("wg0"), Some("WireGuard Tunnel")),
            "Virtual/VPN"
        );
    }

    #[test]
    fn test_parse_ipinfo_org() {
        assert_eq!(
            parse_ipinfo_org("AS5617 Orange Polska Spolka Akcyjna"),
            (
                Some("AS5617".to_string()),
                Some("Orange Polska Spolka Akcyjna".to_string())
            )
        );
        assert_eq!(
            parse_ipinfo_org("Local ISP"),
            (None, Some("Local ISP".to_string()))
        );
    }

    #[test]
    fn test_format_location() {
        assert_eq!(
            format_location(Some("Warsaw".into()), Some("PL".into())),
            Some("Warsaw, PL".to_string())
        );
        assert_eq!(format_location(Some("  ".into()), Some("PL".into())), Some("PL".to_string()));
        assert_eq!(format_location(None, None), None);
    }
}

