"""Select Cloudflare secret sources without crossing environment boundaries."""

import re

PREVIEW_WORKER = re.compile(r"bau-de-berries-api-pr-([1-9][0-9]*)")


def atproto_secret_sources(worker_name=None):
    if worker_name is None:
        return {
        "OZONE_THREAT_SIGNAL_SECRET": "OZONE_THREAT_SIGNAL_SECRET",
        "CONTACT_HASH_SECRET": "CONTACT_HASH_SECRET",
        "TWILIO_ACCOUNT_SID": "TWILIO_ACCOUNT_SID",
        "TWILIO_AUTH_TOKEN": "TWILIO_AUTH_TOKEN",
        "TWILIO_VERIFY_SERVICE_SID": "TWILIO_VERIFY_SERVICE_SID",
            "ATPROTO_JWT_SECRET": "ATPROTO_JWT_SECRET",
            "ATPROTO_REPO_SIGNING_SECRET": "ATPROTO_REPO_SIGNING_SECRET",
            "ATPROTO_PLC_ROTATION_SECRET": "ATPROTO_PLC_ROTATION_SECRET",
            "ATPROTO_STREAM_ACCOUNT_ID": "ATPROTO_STREAM_ACCOUNT_ID",
            "ATPROTO_STREAM_API_TOKEN": "ATPROTO_STREAM_API_TOKEN",
            "FCM_SERVICE_ACCOUNT_JSON": "FCM_SERVICE_ACCOUNT_JSON",
            "ATPROTO_DISCOVERY_RELAY_URL": "ATPROTO_DISCOVERY_RELAY_URL",
        }
    if not PREVIEW_WORKER.fullmatch(worker_name):
        raise ValueError("Unexpected Cloudflare preview Worker name")
    return {
        "OZONE_THREAT_SIGNAL_SECRET": "PREVIEW_OZONE_THREAT_SIGNAL_SECRET",
        "CONTACT_HASH_SECRET": "PREVIEW_CONTACT_HASH_SECRET",
        "TWILIO_ACCOUNT_SID": "PREVIEW_TWILIO_ACCOUNT_SID",
        "TWILIO_AUTH_TOKEN": "PREVIEW_TWILIO_AUTH_TOKEN",
        "TWILIO_VERIFY_SERVICE_SID": "PREVIEW_TWILIO_VERIFY_SERVICE_SID",
        "ATPROTO_JWT_SECRET": "ATPROTO_PREVIEW_JWT_SECRET",
        "ATPROTO_REPO_SIGNING_SECRET": "ATPROTO_PREVIEW_REPO_SIGNING_SECRET",
        "ATPROTO_STREAM_ACCOUNT_ID": "ATPROTO_PREVIEW_STREAM_ACCOUNT_ID",
        "ATPROTO_STREAM_API_TOKEN": "ATPROTO_PREVIEW_STREAM_API_TOKEN",
        "FCM_SERVICE_ACCOUNT_JSON": "FCM_PREVIEW_SERVICE_ACCOUNT_JSON",
        "ATPROTO_DISCOVERY_RELAY_URL": "ATPROTO_PREVIEW_DISCOVERY_RELAY_URL",
    }


def preview_worker_names(workers, open_pr_ids):
    allowed = set(open_pr_ids) | {1212}
    return sorted({
        name
        for worker in workers
        if isinstance((name := worker.get("name")), str)
        and (match := PREVIEW_WORKER.fullmatch(name))
        and int(match.group(1)) in allowed
    })
