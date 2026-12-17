// Vaultemort tokens encode root.[peers.]topic.key.

pub fn root(token: &str) -> &str {
    token.split('.').next().unwrap_or_default()
}

pub fn topic(token: &str) -> &str {
    token.rsplit('.').nth(1).unwrap_or_default()
}

pub fn peer_ids(token: &str) -> Vec<String> {
    let fields: Vec<&str> = token.split('.').collect();
    if fields.len() < 3 {
        return Vec::new();
    }

    let mut peers = Vec::new();
    for field in &fields[1..fields.len() - 2] {
        peers.push((*field).to_owned());
    }

    peers
}
