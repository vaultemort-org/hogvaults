start_service caddy "
chpst -u caddy:caddy env -i \
PATH=/usr/local/bin:/usr/bin:/bin \
PERSISTENT_VOLUME_PATH=\"\${PERSISTENT_VOLUME_PATH}\" \
caddy run --adapter caddyfile --config - <<'EOF'
{
	admin off
	auto_https off
	persist_config off
	servers {
		timeouts {
			read_body 65s
			read_header 10s
		}
	}
	# Do not log request headers (including X-Vault-Token) on proxy errors.
	log {
		exclude http.log.error
	}
}

(proxy_timeouts) {
	transport http {
		dial_timeout 3s
		response_header_timeout 60s
	}
}

(response_headers) {
	header {
		>Cache-Control no-store
		>Referrer-Policy no-referrer
		>X-Content-Type-Options nosniff
	}
}

(setup_gate) {
	@setup_required not {
		file {
			root {\$PERSISTENT_VOLUME_PATH}
			try_files /public-ready
		}
	}
	respond @setup_required \"Private operator setup required\" 503
	@namespace header X-Vault-Namespace *
	respond @namespace \"Vault namespaces are not supported\" 403
	request_body {
		max_size 2097152
	}
}

(vault_upstream) {
	reverse_proxy 127.0.0.1:8200 {
		unhealthy_request_count 16
		header_up -Cookie
		header_up -X-Vault-Namespace
		import proxy_timeouts
	}
}

# Public Vault CLI / Agent API. Match the escaped URI without normalizing the path.
:8000 {
	import response_headers
	@read {
		method GET
		expression {http.request.uri}.matches('^/v1/(sys/seal-status|auth/token/lookup-self|apps/data/[A-Za-z0-9][A-Za-z0-9_.@-]*([?]version=[0-9]+)?|sys/internal/ui/mounts/apps(/[A-Za-z0-9][A-Za-z0-9_.@-]*){0,2})$')
	}
	@renew {
		method POST PUT
		expression {http.request.uri} == '/v1/auth/token/renew-self'
	}
	route {
		import setup_gate
		handle @read {
			import vault_upstream
		}
		handle @renew {
			import vault_upstream
		}
		respond 403
	}
}

# Dashboard API, reachable only on the private Fly network.
:8003 {
	import response_headers
	@health {
		method GET
		path /health
	}
	@ready {
		method GET
		expression {http.request.uri} == '/ready'
	}
	@ui_vault expression {http.request.uri}.matches('^/v1/(sys/seal-status|apps/metadata[?]list=true|apps/(data|metadata)/[A-Za-z0-9][A-Za-z0-9_.@-]*|auth/token/(lookup-self|revoke-self|create|lookup-accessor|revoke-accessor|accessors[?]list=true)|auth/userpass/login/[A-Za-z0-9][A-Za-z0-9_.@-]*|sys/policies/acl/vaultemort-app-[A-Za-z0-9][A-Za-z0-9_.@-]*)$')

	route {
		handle @health {
			rewrite * /v1/sys/seal-status
			import vault_upstream
		}
		import setup_gate
		handle @ready {
			rewrite * /v1/sys/health
			import vault_upstream
		}
		handle @ui_vault {
			import vault_upstream
		}
		respond 403
	}
}
EOF
"
