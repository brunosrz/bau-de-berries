"""Validação de pares de credenciais OAuth antes de sincronizar o Worker."""


def incomplete_oauth_pairs(config):
    """Retorna apenas nomes de provedores com configuração parcial."""
    return [
        provider
        for provider in ("GOOGLE", "GITHUB")
        if bool(config.get(f"{provider}_OAUTH_CLIENT_ID", "").strip())
        != bool(config.get(f"{provider}_OAUTH_CLIENT_SECRET", "").strip())
    ]
