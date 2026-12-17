-- Expression indexes support engagement aggregation over verified remote records.
CREATE INDEX atproto_federated_subject_uri
    ON atproto_federated_records(collection, json_extract(value_json,'$.subject.uri'));
CREATE INDEX atproto_federated_reply_parent
    ON atproto_federated_records(collection, json_extract(value_json,'$.reply.parent.uri'));
CREATE INDEX atproto_federated_created_at
    ON atproto_federated_records(collection, json_extract(value_json,'$.createdAt'));
CREATE INDEX atproto_federated_quote
    ON atproto_federated_records(collection, json_extract(value_json,'$.embed.record.uri'));
CREATE INDEX atproto_federated_quote_media
    ON atproto_federated_records(collection, json_extract(value_json,'$.embed.record.record.uri'));
