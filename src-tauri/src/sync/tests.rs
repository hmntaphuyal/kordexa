use std::sync::{Arc, Mutex};

use rusqlite::params;

use crate::credentials::{CredentialStore, MemoryCredentialStore};
use crate::database::Database;
use crate::sync::crypto::{derive_device_token, group_secret_ref};
use crate::sync::package::validate_signed_package;
use crate::sync::transport::{
    download_from_best_peer, start_peer_server, PeerRequest, PeerRequestHandler, PeerResponse,
};
use crate::sync::{
    accept_join_request_code, add_member_request, add_peer, apply_verified_package,
    approve_or_revoke_member, build_join_request_code, create_group, delete_group,
    deliver_join_request, encode_invitation_code, export_package_json, group_invitation,
    handle_peer_request, join_group_request, list_audit_events, list_groups, list_members,
    list_versions, parse_invitation_code, preview_package_import, publish_version,
    pull_latest_from_peers, record_tombstone, restore_version_as_new, rotate_group_key,
    set_shared_scope, transfer_ownership, CreateGroupInput, JoinGroupInput,
};
use crate::tacacs::{
    create_tacacs_credential, list_syncable_tacacs_credentials, resolve_tacacs_for_login,
    TacacsCredentialInput,
};

struct TestPeerHandler {
    db: Arc<Database>,
    creds: Arc<MemoryCredentialStore>,
}

impl PeerRequestHandler for TestPeerHandler {
    fn handle(&self, request: PeerRequest) -> PeerResponse {
        self.db
            .with_conn(|conn| Ok(handle_peer_request(conn, self.creds.as_ref(), request)))
            .unwrap_or_else(|e| PeerResponse::Error {
                message: e.to_string(),
            })
    }
}

fn insert_session(
    conn: &rusqlite::Connection,
    id: &str,
    name: &str,
    host: &str,
    scope: &str,
    group_id: Option<&str>,
) {
    conn.execute(
        "INSERT INTO sessions (
            id, name, host, port, protocol, terminal_type, timeout_seconds,
            scope, sync_group_id, created_at, updated_at
        ) VALUES (?1, ?2, ?3, 23, 'telnet', 'xterm-256color', 30, ?4, ?5,
            '2026-12-20T00:00:00.000Z', '2026-12-20T00:00:00.000Z')",
        params![id, name, host, scope, group_id],
    )
    .expect("insert session");
}

#[test]
fn tacacs_sync_flag_defaults_true_and_enforces_backend_exclusion() {
    let db = Database::open_in_memory().expect("db");
    let creds = MemoryCredentialStore::default();

    let synced = db
        .with_conn(|conn| {
            create_tacacs_credential(
                conn,
                &creds,
                &TacacsCredentialInput {
                    name: "Shared-NOC".to_string(),
                    username: Some("noc".to_string()),
                    password: Some("shared-pass-123".to_string()),
                    clear_password: None,
                    sync_enabled: None, // must default to true!
                    description: None,
                    scope: Some("shared".to_string()),
                    sync_group_id: None,
                    function_type: None,
                    icon_color: None,
                    button_bar: None,
                    disable_tooltip: None,
                    sort_order: None,
                },
            )
        })
        .expect("create synced tacacs");
    assert!(synced.sync_enabled);
    assert!(synced.has_password);

    let local_only = db
        .with_conn(|conn| {
            create_tacacs_credential(
                conn,
                &creds,
                &TacacsCredentialInput {
                    name: "Personal-Root".to_string(),
                    username: Some("root".to_string()),
                    password: Some("local-only-secret".to_string()),
                    clear_password: None,
                    sync_enabled: Some(false),
                    description: None,
                    scope: Some("shared".to_string()),
                    sync_group_id: None,
                    function_type: None,
                    icon_color: None,
                    button_bar: None,
                    disable_tooltip: None,
                    sort_order: None,
                },
            )
        })
        .expect("create local tacacs");
    assert!(!local_only.sync_enabled);

    // Local login/autofill MUST still work even when sync_enabled = false!
    let resolved = db
        .with_conn(|conn| resolve_tacacs_for_login(conn, &creds, &local_only.id))
        .expect("local autofill works");
    assert_eq!(resolved.username, "root");
    assert_eq!(resolved.password.as_deref(), Some("local-only-secret"));

    // Backend sync filter MUST exclude sync_enabled = false.
    let syncable = db
        .with_conn(|conn| list_syncable_tacacs_credentials(conn, None))
        .expect("list syncable");
    assert_eq!(syncable.len(), 1);
    assert_eq!(syncable[0].id, synced.id);

    // Publish + export MUST exclude local_only and NEVER contain plaintext passwords.
    let created = db
        .with_conn(|conn| {
            create_group(
                conn,
                &creds,
                &CreateGroupInput {
                    name: "ISP-Ops".to_string(),
                    owner_name: "Alice".to_string(),
                    device_name: "Alice-PC".to_string(),
                },
            )
        })
        .expect("create group");
    assert_eq!(created.group.id.len(), 10);
    assert!(created.group.id.starts_with("HP-K-"));
    assert!(created
        .group
        .id
        .chars()
        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-'));
    let pkg = db
        .with_conn(|conn| publish_version(conn, &creds, &created.group.id, "V1"))
        .expect("publish");
    assert_eq!(pkg.payload.tacacs_credentials.len(), 1);
    assert_eq!(pkg.payload.tacacs_credentials[0].name, "Shared-NOC");

    let exported = db
        .with_conn(|conn| export_package_json(conn, &creds, &created.group.id, None, false))
        .expect("export");
    assert!(!exported.contains("Personal-Root"));
    assert!(!exported.contains("shared-pass-123"));
    assert!(!exported.contains("local-only-secret"));
}

#[test]
fn pending_join_request_can_be_removed_locally_without_deleting_user_data() {
    let db = Database::open_in_memory().expect("db");
    let owner_creds = MemoryCredentialStore::default();
    let created = db
        .with_conn(|conn| {
            create_group(
                conn,
                &owner_creds,
                &CreateGroupInput {
                    name: "Wrong-Group".to_string(),
                    owner_name: "Owner".to_string(),
                    device_name: "Owner-PC".to_string(),
                },
            )
        })
        .expect("create group");
    let gid = created.group.id.clone();

    let staff_db = Database::open_in_memory().expect("staff db");
    let staff_creds = MemoryCredentialStore::default();
    let joined = staff_db
        .with_conn(|conn| {
            let group = join_group_request(
                conn,
                &staff_creds,
                &JoinGroupInput {
                    group_id: gid.clone(),
                    group_name: "Wrong group name".to_string(),
                    group_secret: created.invitation.group_secret.clone(),
                    display_name: "Staff".to_string(),
                    device_name: "Staff-PC".to_string(),
                    role: Some("viewer".to_string()),
                    key_version: None,
                    owner_address: None,
                },
            )?;
            insert_session(
                conn,
                "shared-after-delete",
                "Should become personal",
                "10.2.0.1",
                "shared",
                Some(&gid),
            );
            Ok(group)
        })
        .expect("join group");
    assert_eq!(joined.local_role, "viewer");

    let invitation = staff_db
        .with_conn(|conn| group_invitation(conn, &staff_creds, &gid))
        .expect("keyring-backed invitation");
    assert_eq!(invitation.group_name, "Wrong group name");
    assert_eq!(invitation.group_secret, created.invitation.group_secret);
    assert_eq!(
        invitation.key_fingerprint,
        created.invitation.key_fingerprint
    );

    // A pending member has no owner permissions but must still be able to
    // remove an accidentally saved group from the local device.
    staff_db
        .with_conn(|conn| delete_group(conn, &staff_creds, &gid))
        .expect("delete pending group");

    let groups = staff_db
        .with_conn(|conn| list_groups(conn))
        .expect("list groups");
    assert!(groups.is_empty());
    assert!(staff_creds
        .get_secret(&group_secret_ref(&gid, 1))
        .expect("read secret")
        .is_none());
    assert!(staff_db
        .with_conn(|conn| group_invitation(conn, &staff_creds, &gid))
        .is_err());

    let (scope, group_id): (String, Option<String>) = staff_db
        .with_conn(|conn| {
            conn.query_row(
                "SELECT scope, sync_group_id FROM sessions WHERE id = 'shared-after-delete'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(Into::into)
        })
        .expect("session preserved");
    assert_eq!(scope, "personal");
    assert_eq!(group_id, None);
}

#[test]
fn owner_permissions_tombstones_restore_and_personal_isolation() {
    let db = Database::open_in_memory().expect("db");
    let creds = MemoryCredentialStore::default();

    let created = db
        .with_conn(|conn| {
            create_group(
                conn,
                &creds,
                &CreateGroupInput {
                    name: "Core-NOC".to_string(),
                    owner_name: "Owner".to_string(),
                    device_name: "Owner-PC".to_string(),
                },
            )
        })
        .expect("group");
    let gid = created.group.id.clone();

    db.with_conn(|conn| {
        insert_session(
            conn,
            "pers-1",
            "My Private Router",
            "10.0.0.1",
            "personal",
            None,
        );
        insert_session(conn, "sh-1", "Core-RTR-1", "10.1.0.1", "shared", Some(&gid));
        insert_session(conn, "sh-2", "Old-RTR", "10.1.0.2", "shared", Some(&gid));
        Ok(())
    })
    .unwrap();

    let v1 = db
        .with_conn(|conn| publish_version(conn, &creds, &gid, "Initial V1"))
        .expect("publish v1");
    assert_eq!(v1.payload.version_number, 1);
    assert_eq!(v1.payload.sessions.len(), 2);

    // Explicit deletion tombstone for sh-2.
    db.with_conn(|conn| record_tombstone(conn, &gid, "sh-2", "session", None))
        .expect("tombstone");
    let v2 = db
        .with_conn(|conn| publish_version(conn, &creds, &gid, "Removed Old-RTR"))
        .expect("publish v2");
    assert_eq!(v2.payload.version_number, 2);
    assert_eq!(v2.payload.tombstones.len(), 1);

    // Apply V2 on a separate staff database with its own personal session.
    let staff_db = Database::open_in_memory().expect("staff db");
    let staff_creds = MemoryCredentialStore::default();
    staff_db
        .with_conn(|conn| {
            join_group_request(
                conn,
                &staff_creds,
                &JoinGroupInput {
                    group_id: gid.clone(),
                    group_name: "Core-NOC".to_string(),
                    group_secret: created.invitation.group_secret.clone(),
                    display_name: "Bob".to_string(),
                    device_name: "Bob-PC".to_string(),
                    role: Some("viewer".to_string()),
                    key_version: None,
                    owner_address: None,
                },
            )?;
            let members = list_members(conn, &gid)?;
            let bob_id = members[0].id.clone();
            conn.execute(
                "UPDATE sync_members SET status = 'active' WHERE id = ?1",
                params![bob_id],
            )?;
            insert_session(
                conn,
                "staff-priv",
                "Bob Private",
                "192.168.1.5",
                "personal",
                None,
            );
            Ok(())
        })
        .unwrap();

    // Viewer cannot publish!
    let deny = staff_db.with_conn(|conn| publish_version(conn, &staff_creds, &gid, "Rogue"));
    assert!(deny.is_err());

    // Tampered package must be rejected!
    let mut tampered = v2.clone();
    tampered.payload.summary = "Tampered".to_string();
    assert!(
        validate_signed_package(&tampered, Some(&gid), &created.invitation.group_secret).is_err()
    );

    // Offline preview & apply works cleanly.
    let pkg_json = serde_json::to_string(&v2).unwrap();
    let preview = staff_db
        .with_conn(|conn| preview_package_import(conn, &staff_creds, &gid, &pkg_json))
        .expect("preview");
    assert_eq!(preview.deleted_record_ids.len(), 1);
    staff_db
        .with_conn(|conn| apply_verified_package(conn, &staff_creds, &gid, &v2))
        .expect("apply v2");

    // Staff personal session MUST remain untouched!
    let count_priv: i64 = staff_db
        .with_conn(|conn| {
            conn.query_row(
                "SELECT COUNT(*) FROM sessions WHERE id = 'staff-priv' AND scope = 'personal'",
                [],
                |r| r.get(0),
            )
            .map_err(Into::into)
        })
        .unwrap();
    assert_eq!(count_priv, 1);

    // Restoring V1 creates V3 without erasing V2!
    let v3 = db
        .with_conn(|conn| restore_version_as_new(conn, &creds, &gid, 1))
        .expect("restore");
    assert_eq!(v3.payload.version_number, 3);
    let versions = db.with_conn(|conn| list_versions(conn, &gid)).unwrap();
    assert_eq!(versions.len(), 3);

    // Ownership transfer works and audits.
    let pending = db
        .with_conn(|conn| add_member_request(conn, &gid, "Carol", "dev-carol", "Carol-PC", "admin"))
        .unwrap();
    db.with_conn(|conn| approve_or_revoke_member(conn, &gid, &pending.id, "active", None))
        .unwrap();
    let transferred = db
        .with_conn(|conn| transfer_ownership(conn, &gid, &pending.id))
        .unwrap();
    assert_eq!(transferred.owner_member_id, pending.id);

    let audits = db.with_conn(|conn| list_audit_events(conn, &gid)).unwrap();
    assert!(!audits.is_empty());
    let _ = Mutex::new(0);
}

#[test]
fn distributed_temporary_host_serves_staff_when_owner_offline() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    runtime.block_on(async {
        let owner_db = Database::open_in_memory().unwrap();
        let owner_creds = Arc::new(MemoryCredentialStore::default());
        let created = owner_db
            .with_conn(|conn| {
                create_group(
                    conn,
                    owner_creds.as_ref(),
                    &CreateGroupInput {
                        name: "Regional-ISP".to_string(),
                        owner_name: "Owner".to_string(),
                        device_name: "Owner-Laptop".to_string(),
                    },
                )
            })
            .unwrap();
        let gid = created.group.id.clone();
        let secret = created.invitation.group_secret.clone();

        owner_db
            .with_conn(|conn| {
                insert_session(conn, "s-edge", "Edge-RTR", "10.9.0.1", "shared", Some(&gid));
                Ok(())
            })
            .unwrap();
        let v1 = owner_db
            .with_conn(|conn| publish_version(conn, owner_creds.as_ref(), &gid, "V1 from Owner"))
            .unwrap();

        // Office temporary host downloads V1 and starts serving while Owner is "offline".
        let host_db = Database::open_in_memory().unwrap();
        let host_creds = Arc::new(MemoryCredentialStore::default());
        host_db
            .with_conn(|conn| {
                join_group_request(
                    conn,
                    host_creds.as_ref(),
                    &JoinGroupInput {
                        group_id: gid.clone(),
                        group_name: "Regional-ISP".to_string(),
                        group_secret: secret.clone(),
                        display_name: "Office-Host".to_string(),
                        device_name: "Always-On-Box".to_string(),
                        role: Some("temp_host".to_string()),
                        key_version: None,
                        owner_address: None,
                    },
                )?;
                let members = list_members(conn, &gid)?;
                let hid = members[0].id.clone();
                conn.execute(
                    "UPDATE sync_members SET status = 'active' WHERE id = ?1",
                    params![hid],
                )?;
                conn.execute(
                    "UPDATE sync_groups SET hosting_enabled = 1 WHERE id = ?1",
                    params![gid],
                )?;
                apply_verified_package(conn, host_creds.as_ref(), &gid, &v1)?;
                Ok(())
            })
            .unwrap();

        // Register staff member on host and build their auth token.
        let staff_member = host_db
            .with_conn(|conn| {
                add_member_request(conn, &gid, "Staff-1", "dev-staff-1", "Staff-PC", "viewer")
            })
            .unwrap();
        host_db
            .with_conn(|conn| {
                conn.execute(
                    "UPDATE sync_members SET status = 'active' WHERE id = ?1",
                    params![staff_member.id],
                )?;
                Ok(())
            })
            .unwrap();
        let auth_token =
            derive_device_token(&secret, &gid, &staff_member.id, "dev-staff-1").unwrap();

        // Drop owner_db to prove Owner is completely offline!
        drop(owner_db);

        let server = start_peer_server(
            "127.0.0.1",
            0,
            Arc::new(TestPeerHandler {
                db: Arc::new(host_db),
                creds: host_creds.clone(),
            }),
        )
        .await
        .expect("start temp host");

        let (downloaded, source) = download_from_best_peer(
            &[("127.0.0.1".to_string(), server.local_port)],
            &gid,
            "dev-staff-1",
            &auth_token,
        )
        .await
        .expect("staff downloads from temp host");

        assert_eq!(downloaded.payload.version_number, 1);
        assert_eq!(downloaded.payload.sessions.len(), 1);
        assert!(source.contains(&server.local_port.to_string()));
        assert!(host_creds
            .get_secret(&group_secret_ref(&gid, 1))
            .unwrap()
            .is_some());

        server.stop();
    });
}

#[test]
fn invitation_code_roundtrips_and_rejects_tampering_or_invalid_endpoints() {
    let db = Database::open_in_memory().expect("db");
    let creds = MemoryCredentialStore::default();
    let created = db
        .with_conn(|conn| {
            create_group(
                conn,
                &creds,
                &CreateGroupInput {
                    name: "One-Code-Group".to_string(),
                    owner_name: "Owner".to_string(),
                    device_name: "Owner-PC".to_string(),
                },
            )
        })
        .expect("create group");

    let code = encode_invitation_code(
        &created.invitation,
        &[
            "192.168.1.20:47120".to_string(),
            "owner.example:47121".to_string(),
        ],
    )
    .expect("encode invitation");
    assert!(code.starts_with(crate::sync::INVITATION_CODE_PREFIX));

    let parsed = parse_invitation_code(&code).expect("parse invitation");
    assert_eq!(parsed.group_id, created.group.id);
    assert_eq!(parsed.group_name, "One-Code-Group");
    assert_eq!(parsed.key_version, 1);
    assert_eq!(parsed.key_fingerprint, created.invitation.key_fingerprint);
    assert_eq!(parsed.group_secret, created.invitation.group_secret);
    assert_eq!(
        parsed.endpoints,
        vec![
            "192.168.1.20:47120".to_string(),
            "owner.example:47121".to_string()
        ]
    );

    // A malformed code is rejected with a clear validation error.
    assert!(parse_invitation_code("not-a-sync-code").is_err());
    assert!(parse_invitation_code("KDX-SYNC-1.!!!").is_err());

    // Editing the fingerprint must fail code verification.
    let mut tampered = created.invitation.clone();
    tampered.key_fingerprint = "0".repeat(64);
    let tampered_code = encode_invitation_code(&tampered, &[]).expect("encode tampered");
    let error = parse_invitation_code(&tampered_code).expect_err("tampered code rejected");
    assert!(error.to_string().contains("fingerprint"));

    // Owner endpoints are validated before being embedded.
    assert!(encode_invitation_code(&created.invitation, &["missing-port".to_string()]).is_err());
    assert!(encode_invitation_code(&created.invitation, &["host:0".to_string()]).is_err());
}

#[test]
fn rotated_key_is_carried_by_invitation_and_join_request_verifies_on_owner() {
    let owner_db = Database::open_in_memory().expect("owner db");
    let owner_creds = MemoryCredentialStore::default();
    let created = owner_db
        .with_conn(|conn| {
            create_group(
                conn,
                &owner_creds,
                &CreateGroupInput {
                    name: "Rotated-Group".to_string(),
                    owner_name: "Owner".to_string(),
                    device_name: "Owner-PC".to_string(),
                },
            )
        })
        .expect("create group");
    let gid = created.group.id.clone();

    let rotated = owner_db
        .with_conn(|conn| rotate_group_key(conn, &owner_creds, &gid))
        .expect("rotate key");
    assert_eq!(rotated.key_version, 2);
    let code = encode_invitation_code(&rotated, &["127.0.0.1:47120".to_string()])
        .expect("encode rotated invitation");
    let parsed = parse_invitation_code(&code).expect("parse rotated invitation");
    assert_eq!(parsed.key_version, 2);
    assert_eq!(parsed.group_secret, rotated.group_secret);

    let staff_db = Database::open_in_memory().expect("staff db");
    let staff_creds = MemoryCredentialStore::default();
    let join_code = staff_db
        .with_conn(|conn| {
            let group = join_group_request(
                conn,
                &staff_creds,
                &JoinGroupInput {
                    group_id: parsed.group_id.clone(),
                    group_name: parsed.group_name.clone(),
                    group_secret: parsed.group_secret.clone(),
                    display_name: "Staff".to_string(),
                    device_name: "Staff-PC".to_string(),
                    role: Some("viewer".to_string()),
                    key_version: Some(parsed.key_version),
                    owner_address: None,
                },
            )?;
            assert_eq!(group.key_version, 2);
            build_join_request_code(conn, &staff_creds, &gid)
        })
        .expect("build join request with rotated key");
    assert!(staff_creds
        .get_secret(&group_secret_ref(&gid, 2))
        .expect("read secret")
        .is_some());

    let member = owner_db
        .with_conn(|conn| accept_join_request_code(conn, &owner_creds, &join_code))
        .expect("accept rotated join request");
    assert_eq!(member.group_id, gid);
    assert_eq!(member.status, "pending");
    assert_eq!(member.display_name, "Staff");
}

#[test]
fn signed_join_request_creates_pending_owner_member_and_handles_duplicates() {
    let owner_db = Database::open_in_memory().expect("owner db");
    let owner_creds = MemoryCredentialStore::default();
    let created = owner_db
        .with_conn(|conn| {
            create_group(
                conn,
                &owner_creds,
                &CreateGroupInput {
                    name: "Join-Group".to_string(),
                    owner_name: "Owner".to_string(),
                    device_name: "Owner-PC".to_string(),
                },
            )
        })
        .expect("create group");
    let gid = created.group.id.clone();

    let staff_db = Database::open_in_memory().expect("staff db");
    let staff_creds = MemoryCredentialStore::default();
    let join_code = staff_db
        .with_conn(|conn| {
            join_group_request(
                conn,
                &staff_creds,
                &JoinGroupInput {
                    group_id: gid.clone(),
                    group_name: "Join-Group".to_string(),
                    group_secret: created.invitation.group_secret.clone(),
                    display_name: "Invited Staff".to_string(),
                    device_name: "Staff-Laptop".to_string(),
                    role: Some("editor".to_string()),
                    key_version: None,
                    owner_address: None,
                },
            )?;
            build_join_request_code(conn, &staff_creds, &gid)
        })
        .expect("build join request");

    // The owner receives the pending member through the peer handler.
    let response = owner_db
        .with_conn(|conn| {
            Ok(handle_peer_request(
                conn,
                &owner_creds,
                PeerRequest::JoinRequest {
                    request_code: join_code.clone(),
                },
            ))
        })
        .expect("receive request");
    let member_id = match response {
        PeerResponse::JoinRequestAccepted {
            group_id,
            member_id,
            status,
        } => {
            assert_eq!(group_id, gid);
            assert_eq!(status, "pending");
            member_id
        }
        other => panic!("unexpected peer response: {other:?}"),
    };

    let members = owner_db
        .with_conn(|conn| list_members(conn, &gid))
        .expect("list owner members");
    assert!(members.iter().any(|m| {
        m.id == member_id
            && m.display_name == "Invited Staff"
            && m.device_name == "Staff-Laptop"
            && m.role == "editor"
            && m.status == "pending"
    }));

    // Re-sending the same request is idempotent and does not duplicate rows.
    let duplicate = owner_db
        .with_conn(|conn| accept_join_request_code(conn, &owner_creds, &join_code))
        .expect("duplicate request accepted idempotently");
    assert_eq!(duplicate.id, member_id);
    let members_after_duplicate = owner_db
        .with_conn(|conn| list_members(conn, &gid))
        .expect("list members after duplicate");
    assert_eq!(members_after_duplicate.len(), members.len());

    // Owner can approve the pending device, making it active.
    let approved = owner_db
        .with_conn(|conn| approve_or_revoke_member(conn, &gid, &member_id, "active", None))
        .expect("approve pending member");
    assert_eq!(approved.status, "active");

    // Tampered request code is rejected.
    let mut tampered_code = join_code.clone();
    let last = tampered_code.pop().unwrap();
    tampered_code.push(if last == 'A' { 'B' } else { 'A' });
    let tampered =
        owner_db.with_conn(|conn| accept_join_request_code(conn, &owner_creds, &tampered_code));
    assert!(tampered.is_err());

    // Revoked devices cannot rejoin with an old request code.
    owner_db
        .with_conn(|conn| approve_or_revoke_member(conn, &gid, &member_id, "revoked", None))
        .expect("revoke member");
    let revoked = owner_db
        .with_conn(|conn| accept_join_request_code(conn, &owner_creds, &join_code))
        .expect_err("revoked device rejected");
    assert!(revoked.to_string().contains("revoked"));

    // A request for a group unknown on this owner is rejected.
    let wrong_owner_db = Database::open_in_memory().expect("other owner db");
    let wrong_owner_creds = MemoryCredentialStore::default();
    let wrong = wrong_owner_db
        .with_conn(|conn| accept_join_request_code(conn, &wrong_owner_creds, &join_code))
        .expect_err("unknown group rejected");
    assert!(wrong.to_string().contains("not managed"));
}

#[test]
fn join_request_delivery_over_tcp_and_manual_fallback() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    runtime.block_on(async {
        let owner_db = Arc::new(Database::open_in_memory().expect("owner db"));
        let owner_creds = Arc::new(MemoryCredentialStore::default());
        let created = owner_db
            .with_conn(|conn| {
                create_group(
                    conn,
                    owner_creds.as_ref(),
                    &CreateGroupInput {
                        name: "LAN-Group".to_string(),
                        owner_name: "Owner".to_string(),
                        device_name: "Owner-PC".to_string(),
                    },
                )
            })
            .expect("create group");
        let gid = created.group.id.clone();

        let staff_db = Database::open_in_memory().expect("staff db");
        let staff_creds = MemoryCredentialStore::default();
        let join_code = staff_db
            .with_conn(|conn| {
                join_group_request(
                    conn,
                    &staff_creds,
                    &JoinGroupInput {
                        group_id: gid.clone(),
                        group_name: "LAN-Group".to_string(),
                        group_secret: created.invitation.group_secret.clone(),
                        display_name: "LAN Staff".to_string(),
                        device_name: "LAN-PC".to_string(),
                        role: Some("viewer".to_string()),
                        key_version: None,
                        owner_address: None,
                    },
                )?;
                build_join_request_code(conn, &staff_creds, &gid)
            })
            .expect("build join request");

        let server = start_peer_server(
            "127.0.0.1",
            0,
            Arc::new(TestPeerHandler {
                db: owner_db.clone(),
                creds: owner_creds.clone(),
            }),
        )
        .await
        .expect("start owner receiver");

        let endpoint = format!("127.0.0.1:{}", server.local_port);
        let (delivered, message) =
            deliver_join_request(std::slice::from_ref(&endpoint), &join_code).await;
        assert!(delivered, "delivery failed: {message}");
        assert!(message.contains(&endpoint));

        let members = owner_db
            .with_conn(|conn| list_members(conn, &gid))
            .expect("list owner members");
        assert!(members
            .iter()
            .any(|m| m.display_name == "LAN Staff" && m.status == "pending"));

        // Without an included Owner endpoint the invited device gets the
        // manual Join Request Code fallback instructions.
        let (fallback_delivered, fallback_message) = deliver_join_request(&[], &join_code).await;
        assert!(!fallback_delivered);
        assert!(fallback_message.contains("Join Request Code"));

        server.stop();
    });
}

#[test]
fn non_owner_cannot_manage_members_import_join_requests_or_share_records() {
    let owner_db = Database::open_in_memory().expect("owner db");
    let owner_creds = MemoryCredentialStore::default();
    let created = owner_db
        .with_conn(|conn| {
            create_group(
                conn,
                &owner_creds,
                &CreateGroupInput {
                    name: "Role-Gated".to_string(),
                    owner_name: "Owner".to_string(),
                    device_name: "Owner-PC".to_string(),
                },
            )
        })
        .expect("create group");
    let gid = created.group.id.clone();

    let member_db = Database::open_in_memory().expect("member db");
    let member_creds = MemoryCredentialStore::default();
    member_db
        .with_conn(|conn| {
            join_group_request(
                conn,
                &member_creds,
                &JoinGroupInput {
                    group_id: gid.clone(),
                    group_name: "Role-Gated".to_string(),
                    group_secret: created.invitation.group_secret.clone(),
                    display_name: "Viewer".to_string(),
                    device_name: "Viewer-PC".to_string(),
                    role: Some("viewer".to_string()),
                    key_version: None,
                    owner_address: None,
                },
            )?;
            let members = list_members(conn, &gid)?;
            conn.execute(
                "UPDATE sync_members SET status = 'active' WHERE id = ?1",
                params![members[0].id],
            )?;
            insert_session(
                conn,
                "viewer-session",
                "Viewer Router",
                "10.3.0.1",
                "personal",
                None,
            );
            Ok(())
        })
        .expect("join member");

    let approve_attempt = member_db
        .with_conn(|conn| approve_or_revoke_member(conn, &gid, "some-member", "active", None));
    assert!(approve_attempt
        .expect_err("viewer cannot approve members")
        .to_string()
        .contains("Permission denied"));

    let share_attempt =
        member_db.with_conn(|conn| set_shared_scope(conn, &gid, "session", "viewer-session", true));
    assert!(share_attempt
        .expect_err("viewer cannot share records")
        .to_string()
        .contains("Permission denied"));

    // Build a valid signed join request for the same group from a third device.
    let third_db = Database::open_in_memory().expect("third db");
    let third_creds = MemoryCredentialStore::default();
    let join_code = third_db
        .with_conn(|conn| {
            join_group_request(
                conn,
                &third_creds,
                &JoinGroupInput {
                    group_id: gid.clone(),
                    group_name: "Role-Gated".to_string(),
                    group_secret: created.invitation.group_secret.clone(),
                    display_name: "Third".to_string(),
                    device_name: "Third-PC".to_string(),
                    role: Some("viewer".to_string()),
                    key_version: None,
                    owner_address: None,
                },
            )?;
            build_join_request_code(conn, &third_creds, &gid)
        })
        .expect("build third join code");

    let import_attempt =
        member_db.with_conn(|conn| accept_join_request_code(conn, &member_creds, &join_code));
    assert!(import_attempt
        .expect_err("viewer cannot import join requests")
        .to_string()
        .contains("Permission denied"));

    // The Owner can still accept and approve the third device.
    let accepted = owner_db
        .with_conn(|conn| accept_join_request_code(conn, &owner_creds, &join_code))
        .expect("owner accepts join request");
    assert_eq!(accepted.status, "pending");
    let approved = owner_db
        .with_conn(|conn| approve_or_revoke_member(conn, &gid, &accepted.id, "active", None))
        .expect("owner approves member");
    assert_eq!(approved.status, "active");
}

#[test]
fn approved_member_pulls_latest_shared_data_and_becomes_active() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    runtime.block_on(async {
        let owner_db = Arc::new(Database::open_in_memory().expect("owner db"));
        let owner_creds = Arc::new(MemoryCredentialStore::default());
        let created = owner_db
            .with_conn(|conn| {
                create_group(
                    conn,
                    owner_creds.as_ref(),
                    &CreateGroupInput {
                        name: "Pull-Group".to_string(),
                        owner_name: "Owner".to_string(),
                        device_name: "Owner-PC".to_string(),
                    },
                )
            })
            .expect("create group");
        let gid = created.group.id.clone();
        let secret = created.invitation.group_secret.clone();

        owner_db
            .with_conn(|conn| {
                insert_session(
                    conn,
                    "shared-router",
                    "Edge Router",
                    "10.20.0.1",
                    "personal",
                    None,
                );
                set_shared_scope(conn, &gid, "session", "shared-router", true)?;
                Ok(())
            })
            .expect("share session");

        let member_db = Arc::new(Database::open_in_memory().expect("member db"));
        let member_creds = Arc::new(MemoryCredentialStore::default());
        let join_code = member_db
            .with_conn(|conn| {
                join_group_request(
                    conn,
                    member_creds.as_ref(),
                    &JoinGroupInput {
                        group_id: gid.clone(),
                        group_name: "Pull-Group".to_string(),
                        group_secret: secret.clone(),
                        display_name: "Member".to_string(),
                        device_name: "Member-PC".to_string(),
                        role: Some("viewer".to_string()),
                        key_version: None,
                        owner_address: None,
                    },
                )?;
                build_join_request_code(conn, member_creds.as_ref(), &gid)
            })
            .expect("member join request");

        // Owner receives and approves the member.
        let pending = owner_db
            .with_conn(|conn| accept_join_request_code(conn, owner_creds.as_ref(), &join_code))
            .expect("owner accepts member");
        owner_db
            .with_conn(|conn| approve_or_revoke_member(conn, &gid, &pending.id, "active", None))
            .expect("owner approves member");

        let server = start_peer_server(
            "127.0.0.1",
            0,
            Arc::new(TestPeerHandler {
                db: owner_db.clone(),
                creds: owner_creds.clone(),
            }),
        )
        .await
        .expect("start owner receiver");
        member_db
            .with_conn(|conn| add_peer(conn, &gid, "127.0.0.1", server.local_port))
            .expect("configure owner peer");

        let member_creds_dyn: Arc<dyn CredentialStore> = member_creds.clone();
        // First pull confirms approval even though no version has been published yet.
        let first = pull_latest_from_peers(member_db.clone(), member_creds_dyn.clone(), &gid)
            .await
            .expect("check approval");
        assert!(!first.synced);
        let member_status: String = member_db
            .with_conn(|conn| {
                conn.query_row(
                    "SELECT status FROM sync_members WHERE group_id = ?1",
                    params![gid],
                    |row| row.get(0),
                )
                .map_err(Into::into)
            })
            .expect("read member status");
        assert_eq!(member_status, "active");

        // Owner publishes the shared session and the member pulls it.
        owner_db
            .with_conn(|conn| publish_version(conn, owner_creds.as_ref(), &gid, "Shared V1"))
            .expect("publish version");
        let pulled = pull_latest_from_peers(member_db.clone(), member_creds_dyn, &gid)
            .await
            .expect("pull shared version");
        assert!(pulled.synced);
        assert_eq!(pulled.version_number, 1);
        assert_eq!(pulled.group.current_version, 1);

        member_db
            .with_conn(|conn| {
                let (name, scope, group_id): (String, String, Option<String>) = conn.query_row(
                    "SELECT name, scope, sync_group_id FROM sessions WHERE id = 'shared-router'",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )?;
                assert_eq!(name, "Edge Router");
                assert_eq!(scope, "shared");
                assert_eq!(group_id.as_deref(), Some(gid.as_str()));
                Ok(())
            })
            .expect("member applied shared session");

        server.stop();
    });
}
