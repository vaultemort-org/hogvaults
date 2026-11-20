pub(crate) mod audit_log;
pub(crate) mod vault;

#[cfg(test)]
pub(crate) mod _tests {
    pub(crate) mod fake_vault;
}
