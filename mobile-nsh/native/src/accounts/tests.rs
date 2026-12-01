use super::*;

#[test]
fn saved_accounts_round_trip_avatar_and_exact_uid_alongside_legacy_entries() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("mobile-accounts.json");
    let legacy = r#"{"active":null,"saved":[{"uid":31,"name":"First"}]}"#;
    std::fs::write(&file, legacy).unwrap();
    let mut saved = Accounts::read(root.path()).unwrap();
    assert_eq!(AccountList::from(saved.clone()).accounts[0].avatar, None);

    let user: pixeval_mako::TokenUser = serde_json::from_value(serde_json::json!({
        "id": "9007199254740993", "name": "Second", "account": "second",
        "profile_image_urls": { "px_170x170": "https://i.pximg.net/user-profile/second.jpg" }
    }))
    .unwrap();
    let account = Account::try_from(user).unwrap();
    saved.active = Some(account.uid);
    saved.remember(account);
    saved.write(root.path()).unwrap();
    let payload: serde_json::Value =
        serde_json::from_reader(std::fs::File::open(file).unwrap()).unwrap();
    assert!(payload["saved"][0].get("avatar").is_none());
    let list = AccountList::from(Accounts::read(root.path()).unwrap());
    assert_eq!(list.active_uid.as_deref(), Some("9007199254740993"));
    assert_eq!(list.accounts[1].uid, "9007199254740993");
    assert_eq!(
        list.accounts[1].avatar.as_deref(),
        Some("https://i.pximg.net/user-profile/second.jpg")
    );
}

#[test]
fn two_accounts_restore_their_own_settings_files_and_credentials() {
    use std::fs;
    let _single_runtime = crate::RUNTIME_TEST.lock().unwrap();
    let root = tempfile::tempdir().unwrap();
    let base = root.path();
    let vault = Arc::new(binding::tests::Vault::default());
    let switch = |action| {
        Transition::prepare(base, action, vault.as_ref())
            .unwrap()
            .activate(base, vault.clone())
            .unwrap()
            .0
    };
    let a = NonZeroU64::new(31).unwrap();
    let b = NonZeroU64::new(42).unwrap();
    let file = |session: &MobileRuntime| {
        PathBuf::from(session.directories().downloads).join("same-work.png")
    };
    for (uid, value, token) in [
        (a, "first", "fixture-token-a"),
        (b, "second", "fixture-token-b"),
    ] {
        let (session, active) = switch(Action::Login(
            Account {
                uid,
                name: value.into(),
                avatar: None,
            },
            token.into(),
            1,
        ));
        assert_eq!(active.uid, Some(uid));
        assert_eq!(session.subscription_owner_id(), Some(uid.get() as i64));
        assert!(session.client().get_user().is_none());
        vault.set(Some(uid), vault::Secret::SauceNao, value).unwrap();
        let cookie = format!("fixture={value}");
        active.binding.as_ref().unwrap().set_cookie(Some(&cookie)).unwrap();
        session.client().set_profile_cookie(Some(cookie));
        fs::write(file(&session), value).unwrap();
        let payload = serde_json::json!({"id":7,"title":value,"type":"illust",
            "user":{"id":3,"name":"Fixture","account":"fixture"},"image_urls":{},
            "create_date":"2024-01-01T00:00:00Z","page_count":1});
        session
            .storage()
            .download()
            .add_or_replace_download_history(
                "7".into(),
                Some("Mako.Model.Illustration".into()),
                file(&session).display().to_string(),
                7,
                Some("Original".into()),
                None,
                payload.to_string(),
            )
            .unwrap();
        let mut prefs = session.preferences();
        prefs.download_concurrency = if uid == a { 2 } else { 7 };
        session.update_preferences(prefs).unwrap();
        assert!(
            session
                .storage()
                .get_mobile_refresh_token()
                .unwrap()
                .is_none()
        );
        assert!(
            !fs::read_to_string(base.join("mobile-accounts.json"))
                .unwrap()
                .contains("fixture-token")
        );
    }
    {
        let (restored, active) = restore(base, vault.clone()).unwrap();
        assert_eq!(active.uid, Some(b));
        assert_eq!(fs::read_to_string(file(&restored)).unwrap(), "second");
        assert_eq!(restored.preferences().download_concurrency, 7);
        assert_eq!(
            restored.downloads().current_page_snapshot().ordinary_items[0].title,
            "second"
        );
    }
    let (first, active) = switch(Action::Switch(a));
    assert_eq!(fs::read_to_string(file(&first)).unwrap(), "first");
    assert_eq!(first.preferences().download_concurrency, 2);
    assert_eq!(
        first.downloads().current_page_snapshot().ordinary_items[0].title,
        "first"
    );
    let stale = first.client();
    assert!(stale.has_profile_cookie());
    assert!(!fs::read_to_string(PathBuf::from(first.directories().data).join("mobile.json")).unwrap().contains("fixture="));
    active.binding.unwrap().retire().unwrap();
    drop(first);
    assert!(!stale.has_profile_cookie());
    let (guest, active) = switch(Action::Logout);
    assert_eq!(active.uid, None);
    assert!(!guest.client().has_profile_cookie());
    assert!(vault.get(Some(a), vault::Secret::SauceNao).unwrap().is_none());
    assert_eq!(vault.get(Some(b), vault::Secret::SauceNao).unwrap().as_deref(), Some("second"));
    assert!(vault.get(Some(a), vault::Secret::Cookie).unwrap().is_none());
    assert_eq!(vault.get(Some(b), vault::Secret::Cookie).unwrap().as_deref(), Some("fixture=second"));
    assert!(!file(&guest).exists());
    assert!(
        guest
            .downloads()
            .current_page_snapshot()
            .ordinary_items
            .is_empty()
    );
    assert!(vault.read(a).unwrap().is_none());
    stale.notify_auth_invalidated("expired");
    assert_eq!(vault.read(b).unwrap().as_deref(), Some("fixture-token-b"));
    assert_eq!(
        fs::read_to_string(catalog::profile_root(base, Some(a)).join("downloads/same-work.png"))
            .unwrap(),
        "first"
    );
    drop(guest);
    let unknown = NonZeroU64::new(99).unwrap();
    assert!(Transition::prepare(base, Action::Switch(unknown), vault.as_ref()).is_err());
    drop(switch(Action::Switch(b)));
    let invalid = catalog::profile_root(base, Some(unknown)).join("profile");
    fs::create_dir_all(&invalid).unwrap();
    fs::write(invalid.join("mobile.json"), "{").unwrap();
    let broken = Transition::prepare(
        base,
        Action::Login(
            Account {
                uid: unknown,
                name: "broken".into(),
                avatar: None,
            },
            "never-saved".into(),
            2,
        ),
        vault.as_ref(),
    )
    .unwrap();
    assert!(broken.activate(base, vault.clone()).is_err());
    assert!(vault.read(unknown).unwrap().is_none());
    assert_eq!(restore(base, vault.clone()).unwrap().1.uid, Some(b));
    vault.remove(b).unwrap();
    assert!(restore(base, vault).unwrap().1.uid.is_none());
    assert!(Accounts::read(base).unwrap().active.is_none());
}
