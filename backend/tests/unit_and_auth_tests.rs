use stocksense_backend::{
    models::{
        purchase_order::{PO_APPROVED, PO_CANCELLED, PO_DRAFT, PO_ORDERED, PO_PENDING, PO_RECEIVED},
        user::{ROLE_ADMIN, ROLE_STORE_MANAGER},
    },
    services::{
        auth_service::{
            create_jwt, hash_password, validate_email, validate_password, validate_role,
            verify_jwt, verify_password,
        },
        inventory_service::normalize_movement_type,
        purchase_order_service::{
            is_valid_status, is_valid_transition, requires_admin_for_status,
        },
        replenishment_service::calculate_suggested_quantity,
    },
};
use uuid::Uuid;

const TEST_SECRET: &str = "this_is_a_test_jwt_secret_key_with_more_than_32_characters";

#[test]
fn replenishment_calculates_exact_shortfall_from_spec_example() {
    // Current stock = 10, reorder threshold = 20, target stock = 50 -> 40
    assert_eq!(calculate_suggested_quantity(10, 20, 50), Some(40));
}

#[test]
fn replenishment_does_not_trigger_at_or_above_threshold() {
    assert_eq!(calculate_suggested_quantity(20, 20, 50), None);
    assert_eq!(calculate_suggested_quantity(25, 20, 50), None);
}

#[test]
fn replenishment_never_returns_negative_or_zero() {
    assert_eq!(calculate_suggested_quantity(10, 20, 10), None);
    assert_eq!(calculate_suggested_quantity(15, 20, 5), None);
    // Negative current stock clamped to 0 so suggestion is target_stock
    assert_eq!(calculate_suggested_quantity(-5, 20, 50), Some(50));
}

#[test]
fn replenishment_handles_zero_stock() {
    assert_eq!(calculate_suggested_quantity(0, 1, 25), Some(25));
    assert_eq!(calculate_suggested_quantity(0, 0, 25), None);
}

#[test]
fn password_hashing_uses_argon2_and_rejects_wrong_password() {
    let hash = hash_password("StrongPass123!").expect("hash should succeed");
    assert!(hash.starts_with("$argon2"));
    assert_ne!(hash, "StrongPass123!");
    assert!(verify_password("StrongPass123!", &hash).expect("verify should succeed"));
    assert!(!verify_password("WrongPass123!", &hash).expect("verify should succeed"));
}

#[test]
fn jwt_roundtrip_and_invalid_secret_rejection() {
    let uid = Uuid::new_v4();
    let token = create_jwt(uid, "admin@stocksense.io", ROLE_ADMIN, TEST_SECRET, 24)
        .expect("jwt should encode");

    let claims = verify_jwt(&token, TEST_SECRET).expect("jwt should decode");
    assert_eq!(claims.sub, uid.to_string());
    assert_eq!(claims.email, "admin@stocksense.io");
    assert_eq!(claims.role, ROLE_ADMIN);

    let err = verify_jwt(&token, "different_secret_key_that_is_at_least_32_characters_long");
    assert!(err.is_err(), "token signed with another secret must fail");
}

#[test]
fn jwt_rejects_expired_token() {
    let uid = Uuid::new_v4();
    let token = create_jwt(uid, "expired@stocksense.io", ROLE_STORE_MANAGER, TEST_SECRET, -2)
        .expect("expired jwt encodes");
    assert!(verify_jwt(&token, TEST_SECRET).is_err());
}

#[test]
fn validation_helpers_reject_bad_inputs() {
    assert!(validate_email("valid@stocksense.io").is_ok());
    assert!(validate_email("not-an-email").is_err());
    assert!(validate_email("").is_err());

    assert!(validate_password("12345678").is_ok());
    assert!(validate_password("short").is_err());

    assert_eq!(validate_role("admin").unwrap(), ROLE_ADMIN);
    assert_eq!(validate_role("store_manager").unwrap(), ROLE_STORE_MANAGER);
    assert!(validate_role("SUPERUSER").is_err());
}

#[test]
fn purchase_order_state_machine_and_rbac() {
    assert!(is_valid_status(PO_PENDING));
    assert!(!is_valid_status("UNKNOWN"));

    assert!(is_valid_transition(PO_DRAFT, PO_PENDING));
    assert!(is_valid_transition(PO_PENDING, PO_APPROVED));
    assert!(is_valid_transition(PO_APPROVED, PO_ORDERED));
    assert!(is_valid_transition(PO_ORDERED, PO_RECEIVED));
    assert!(!is_valid_transition(PO_RECEIVED, PO_PENDING));
    assert!(!is_valid_transition(PO_CANCELLED, PO_APPROVED));
    assert!(!is_valid_transition(PO_PENDING, PO_RECEIVED));

    assert!(requires_admin_for_status(PO_APPROVED));
    assert!(requires_admin_for_status(PO_ORDERED));
    assert!(!requires_admin_for_status(PO_PENDING));
    assert!(!requires_admin_for_status(PO_CANCELLED));
}

#[test]
fn movement_type_normalization() {
    assert_eq!(normalize_movement_type("in").unwrap(), "IN");
    assert_eq!(normalize_movement_type("po_receipt").unwrap(), "PO_RECEIPT");
    assert!(normalize_movement_type("INVALID_TYPE").is_err());
}
