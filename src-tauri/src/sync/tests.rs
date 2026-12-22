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
    add_member_request, apply_verified_package, approve_or_revoke_member, create_group,
    delete_group, export_package_json, group_invitation, handle_peer_request, join_group_request,
    list_audit_events, list_groups, list_members, list_versions, preview_package_import,
    publish_version, record_tombstone, restore_version_as_new, transfer_ownership,
    CreateGroupInput, JoinGroupInput,
};
use crate::tacacs::{
    create_tacacs_credential, list_syncable_tacacs_credentials, resolve_tacacs_for_login,
    TacacsCredentialInput,
};

struct TestPeerHandler {
    db: Database,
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
                db: host_db,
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
