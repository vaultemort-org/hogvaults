auto_auth {
  method "token_file" {
    config = {
      token_file_path = "/run/vaultemort-demo/token"
    }
  }
}

template_config {
  static_secret_render_interval = "15s"
}

env_template "SECRET_DEMO_VALUE" {
  contents = "{{ with secret \"apps/data/b4650b39-bcaa-42a5-a57b-1a918294a2e6\" }}{{ .Data.data.SECRET_DEMO_VALUE }}{{ end }}"
  error_on_missing_key = true
}

env_template "SECRET_DEMO_API_KEY" {
  contents = "{{ with secret \"apps/data/b4650b39-bcaa-42a5-a57b-1a918294a2e6\" }}{{ .Data.data.SECRET_DEMO_API_KEY }}{{ end }}"
  error_on_missing_key = true
}

exec {
  command = ["/usr/local/bin/vaultemort-demo"]
  restart_on_secret_changes = "always"
}
