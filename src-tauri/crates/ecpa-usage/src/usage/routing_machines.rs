use super::{usage_target, UsageRecord};
use rusqlite::Connection;
use std::{collections::HashMap, fs, net::IpAddr, path::Path};

fn load(conn: &Connection) -> Option<HashMap<IpAddr, String>> {
    let target = usage_target()?;
    let root = Path::new(conn.path()?).parent()?;
    if root.file_name()?.to_str()? != target.usage_id() {
        return None;
    }
    let data = fs::read(root.join("routing-machines.json")).ok()?;
    let mut machines: HashMap<IpAddr, String> = serde_json::from_slice(&data).ok()?;
    machines.retain(|_, name| {
        name.len() <= 24
            && name.starts_with(|c: char| c.is_ascii_alphabetic())
            && !name.ends_with(' ')
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b" _-".contains(&b))
    });
    Some(machines)
}

fn last_hop(record: &UsageRecord) -> Option<IpAddr> {
    let peer: IpAddr = record.client_ip.as_deref()?.trim().parse().ok()?;
    if !peer.is_loopback() {
        return None;
    }
    // Only the final hop appended by the local proxy is eligible. Never search earlier entries.
    let forwarded = record.x_forwarded_for.as_deref()?;
    forwarded.rsplit(',').next()?.trim().parse().ok()
}

pub(super) fn apply(conn: &Connection, items: &mut [UsageRecord]) {
    let Some(machines) = load(conn) else { return };
    for record in items {
        record.routing_machine = last_hop(record).and_then(|ip| machines.get(&ip)).cloned();
    }
}
