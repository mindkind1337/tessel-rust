#[path = "../src/ssh_profile.rs"]
pub mod ssh_profile;

use ssh_profile::{Draft, Error, Profile, Source};

#[test]
fn profiles_match_the_vue_validation_and_argument_vectors() {
    let fixtures: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/ssh_profile_vue.json")).unwrap();
    for case in fixtures["profiles"].as_array().unwrap() {
        let profile: Profile = serde_json::from_value(case["input"].clone()).unwrap();
        match profile.checked() {
            Err(error) => assert_eq!(error.code(), case["error"].as_str().unwrap(), "{case}"),
            Ok(profile) => {
                assert!(case["error"].is_null(), "{case}");
                assert_eq!(profile.label, case["label"].as_str().unwrap(), "{case}");
                let mut expected: Vec<String> =
                    serde_json::from_value(case["args"].clone()).unwrap();
                expected.insert(expected.len() - 1, "--".into());
                assert_eq!(profile.argv().unwrap(), expected, "{case}");
            }
        }
    }
}

#[test]
fn pasted_endpoints_match_the_vue_parser_vectors() {
    let fixtures: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/ssh_profile_vue.json")).unwrap();
    for case in fixtures["inputs"].as_array().unwrap() {
        let raw = case["input"].as_str().unwrap();
        let parsed = ssh_profile::parse_input(raw);
        let expected = &case["expected"];
        if expected.is_null() {
            assert_eq!(parsed, None, "{raw}");
        } else {
            let parsed = parsed.unwrap();
            assert_eq!(parsed.host, expected["host"].as_str().unwrap(), "{raw}");
            assert_eq!(
                parsed.username.as_deref(),
                expected["username"].as_str(),
                "{raw}"
            );
            assert_eq!(
                parsed.port.map(u64::from),
                expected["port"].as_u64(),
                "{raw}"
            );
            assert_eq!(
                parsed.invalid_port,
                expected["invalidPort"].as_bool().unwrap_or(false),
                "{raw}"
            );
        }
    }
}

#[test]
fn editing_a_config_profile_pins_the_displayed_endpoint_and_drops_a_changed_alias() {
    let imported = Profile {
        host: "fe80::1%eth0".into(),
        config_host: "production".into(),
        source: Source::SshConfig,
        port: 2222,
        username: "deploy".into(),
        identity_file: "C:\\keys\\my key".into(),
        ..Default::default()
    }
    .checked()
    .unwrap();
    assert_eq!(imported.argv().unwrap(), ["--", "production"]);
    let mut draft = Draft::from_profile(&imported);
    let edited = draft.profile().unwrap();
    assert_eq!(edited.source, Source::Manual);
    assert_eq!(
        edited.argv().unwrap(),
        [
            "-o",
            "HostName=fe80::1%%eth0",
            "-p",
            "2222",
            "-l",
            "deploy",
            "-i",
            "C:\\keys\\my key",
            "--",
            "production"
        ]
    );
    draft.host = "other.example".into();
    draft.identity_file.clear();
    let changed = draft.profile().unwrap();
    assert_eq!(changed.config_host, "other.example");
    assert_eq!(
        changed.argv().unwrap(),
        ["-p", "2222", "-l", "deploy", "--", "other.example"]
    );
    let restored: Profile =
        serde_json::from_str(&serde_json::to_string(&changed).unwrap()).unwrap();
    assert_eq!(restored, changed);
}

#[test]
fn form_precedence_and_invalid_ports_never_silently_choose_another_endpoint() {
    let mut draft = Draft {
        host: "ssh://deploy@server:2222".into(),
        ..Default::default()
    };
    assert_eq!(draft.profile().unwrap().port, 2222);
    draft.port = "22".into();
    assert_eq!(draft.profile().unwrap().port, 2222);
    draft.port = "2022".into();
    draft.username = "explicit".into();
    let p = draft.profile().unwrap();
    assert_eq!((p.port, p.username.as_str()), (2022, "explicit"));
    for endpoint in [
        "server:0",
        "server:65536",
        "server:no",
        "ssh://server:65536",
        "[::1]:-1",
    ] {
        draft.host = endpoint.into();
        assert_eq!(draft.profile(), Err(Error::PortInvalid), "{endpoint}");
    }
    draft.host = "server".into();
    for raw in ["0", "65536", "1.5", "1e2", "-1", "+22"] {
        draft.port = raw.into();
        assert_eq!(draft.profile(), Err(Error::PortInvalid), "{raw}");
    }
}

#[test]
fn all_options_remain_separate_arguments_and_unsafe_values_are_refused_after_deserialization() {
    assert!(ssh_profile::valid_config_alias("\u{00e9}quipe.example"));
    assert!(!ssh_profile::valid_config_alias("profile/abcdef"));
    assert!(!ssh_profile::valid_config_alias("-oProxyCommand=bad"));
    let profile = Profile {
        host: "server".into(),
        identity_file: "C:\\keys\\test key".into(),
        proxy_command: "cloudflared access ssh --hostname %h".into(),
        jump_host: "user@bastion:2222".into(),
        ..Default::default()
    };
    assert_eq!(
        profile.argv().unwrap(),
        [
            "-i",
            "C:\\keys\\test key",
            "-J",
            "user@bastion:2222",
            "-o",
            "ProxyCommand=cloudflared access ssh --hostname %h",
            "--",
            "server"
        ]
    );
    for value in ["-option", "host\ncommand", "a;b", "a b", "$(x)", "`x`"] {
        let mut p = profile.clone();
        p.host = value.into();
        let loaded: Profile = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert!(loaded.argv().is_err(), "{value}");
    }
}

#[test]
fn native_form_fields_build_a_profile_and_preserve_invalid_input() {
    use ssh_profile::Field;
    let mut draft = Draft {
        host: "server".into(),
        ..Default::default()
    };
    assert!(!draft.has_options());
    for (field, value) in [
        (Field::Label, "Development"),
        (Field::Username, "deploy"),
        (Field::Port, "2222"),
        (Field::IdentityFile, "C:/my keys/id"),
        (Field::ProxyCommand, "nc %h %p"),
        (Field::JumpHost, "bastion"),
    ] {
        assert!(!field.label(true).is_empty());
        assert!(!field.label(false).is_empty());
        draft.set_field(field, value.into());
    }
    let profile = draft.profile().unwrap();
    assert_eq!(profile.port, 2222);
    assert_eq!(profile.username, "deploy");
    assert_eq!(profile.identity_file, "C:/my keys/id");
    assert_eq!(profile.proxy_command, "nc %h %p");
    assert_eq!(profile.jump_host, "bastion");
    assert!(draft.has_options());
    draft.set_field(Field::Port, "70000".into());
    assert_eq!(draft.profile(), Err(Error::PortInvalid));
    assert!(Error::PortInvalid.message(true).contains("65535"));
    assert!(Error::PortInvalid.message(false).contains("65535"));
    assert_eq!(draft.field(Field::Port), "70000");
}

#[test]
fn leaving_host_field_expands_valid_endpoints_and_preserves_invalid_drafts() {
    let mut draft = Draft::default();
    let mut host = "ssh://deploy@example:2222".to_owned();
    draft.expand_endpoint(&mut host);
    assert_eq!(
        (host.as_str(), draft.username.as_str(), draft.port.as_str()),
        ("example", "deploy", "2222")
    );
    host = "other@example:42".into();
    draft.expand_endpoint(&mut host);
    assert_eq!(
        (host.as_str(), draft.username.as_str(), draft.port.as_str()),
        ("example", "deploy", "2222")
    );
    host = "example:70000".into();
    let previous = draft.clone();
    draft.expand_endpoint(&mut host);
    assert_eq!(host, "example:70000");
    assert_eq!(draft, previous);
}

#[test]
fn editing_identity_tracks_the_current_draft_without_duplicate_names() {
    let profile = Profile {
        host: "lab.example".into(),
        username: "audit".into(),
        port: 2200,
        identity_file: "C:/keys/read only".into(),
        ..Default::default()
    };
    assert_eq!(
        profile.subtitle(),
        "audit@lab.example:2200 • C:/keys/read only"
    );
    let mut draft = Draft {
        label: "Lab".into(),
        username: "audit".into(),
        port: "2200".into(),
        ..Default::default()
    };
    assert_eq!(
        draft.editing_summary("lab.example").as_deref(),
        Some("Lab · audit@lab.example:2200")
    );
    draft.port = "2222".into();
    assert_eq!(
        draft.editing_summary("lab.example").as_deref(),
        Some("Lab · audit@lab.example:2222")
    );
    assert_eq!(draft.editing_summary("").as_deref(), Some("Lab"));
    draft.label = "audit@lab.example:2222".into();
    assert_eq!(
        draft.editing_summary("lab.example").as_deref(),
        Some("audit@lab.example:2222")
    );
    assert_eq!(Draft::default().editing_summary(""), None);
}
