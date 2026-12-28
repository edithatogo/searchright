//! Offline adversarial DNS-pinning and endpoint-policy tests for LP-004.

use std::net::IpAddr;

use evidence_search_core::{ProviderError, validate_resolved_endpoint_addresses};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn rejects_loopback_private_link_local_metadata_cgnat_mapped_and_unspecified_ips() -> TestResult {
    let prohibited: &[&str] = &[
        "127.0.0.1",
        "127.0.1.1",
        "::1",
        "10.0.0.1",
        "10.255.255.254",
        "172.16.0.1",
        "172.31.255.254",
        "192.168.0.1",
        "192.168.1.42",
        "169.254.169.254",
        "169.254.170.2",
        "fe80::1",
        "100.64.0.1",
        "100.127.255.254",
        "::ffff:127.0.0.1",
        "::ffff:10.0.0.1",
        "::ffff:169.254.169.254",
        "0.0.0.0",
        "::",
        "fc00::1",
        "fd12:3456:789a::1",
    ];

    for raw in prohibited {
        let ip: IpAddr = raw.parse()?;
        let result =
            validate_resolved_endpoint_addresses("pubmed", "eutils.ncbi.nlm.nih.gov", &[ip]);
        assert!(
            matches!(result, Err(ProviderError::PolicyViolation { .. })),
            "expected prohibited IP {raw} to be rejected, got {result:?}"
        );
    }
    Ok(())
}

#[test]
fn rejects_mixed_public_and_private_dns_answer() -> TestResult {
    let public_ip: IpAddr = "130.14.29.110".parse()?;
    let private_ip: IpAddr = "169.254.169.254".parse()?;
    let result = validate_resolved_endpoint_addresses(
        "pubmed",
        "eutils.ncbi.nlm.nih.gov",
        &[public_ip, private_ip],
    );
    assert!(matches!(result, Err(ProviderError::PolicyViolation { .. })));
    Ok(())
}

#[test]
fn accepts_valid_public_ipv4_and_ipv6_addresses() -> TestResult {
    let public_v4: IpAddr = "130.14.29.110".parse()?;
    let public_v6: IpAddr = "2607:f220:41e:4290::110".parse()?;
    assert!(
        validate_resolved_endpoint_addresses("pubmed", "eutils.ncbi.nlm.nih.gov", &[public_v4])
            .is_ok()
    );
    assert!(
        validate_resolved_endpoint_addresses("pubmed", "eutils.ncbi.nlm.nih.gov", &[public_v6])
            .is_ok()
    );
    Ok(())
}
