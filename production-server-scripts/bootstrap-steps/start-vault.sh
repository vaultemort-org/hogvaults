export VAULT_API_ADDR="http://127.0.0.1:8200"
export VAULT_CLUSTER_ADDR="http://127.0.0.1:8201"

cat > /tmp/vaultemort-vault.hcl <<EOF
ui = true
disable_mlock = true

listener "tcp" {
  address = "127.0.0.1:8200"
  cluster_address = "127.0.0.1:8201"
  tls_disable = true
}

storage "raft" {
  path = "$storage/raft"
  node_id = "vaultemort"
}
EOF

start_service vault "vault server -config=/tmp/vaultemort-vault.hcl"
