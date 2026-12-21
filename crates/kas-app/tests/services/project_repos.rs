//! Primary-repo flag on create and rescan.

use super::*;

#[tokio::test]
async fn create_flags_the_first_discovered_repo_as_primary() {
    let (_root, root_path, scanner, projects) = project_service_with_root();
    let api = root_path.join("api");
    let web = root_path.join("web");
    std::fs::create_dir_all(&api).unwrap();
    std::fs::create_dir_all(&web).unwrap();
    scanner.script_ok(FolderScan {
        root: root_path.clone(),
        root_is_repo: false,
        repos: vec![detected_repo(api, true), detected_repo(web, true)],
        has_other_files: true,
    });
    let created = projects
        .create(new_project("Shop", root_path))
        .await
        .expect("create");
    assert!(created.repos()[0].is_primary());
    assert!(!created.repos()[1].is_primary());
}

#[tokio::test]
async fn create_flags_the_root_repo_as_primary() {
    let (_root, root_path, scanner, projects) = project_service_with_root();
    let nested = root_path.join("web");
    std::fs::create_dir_all(&nested).unwrap();
    scanner.script_ok(FolderScan {
        root: root_path.clone(),
        root_is_repo: true,
        repos: vec![
            detected_repo(nested, true),
            detected_repo(root_path.clone(), true),
        ],
        has_other_files: true,
    });
    let created = projects
        .create(new_project("Rooted", root_path.clone()))
        .await
        .expect("create");
    let primary = created.primary_repo().expect("primary");
    assert_eq!(primary.path(), root_path.as_path());
    assert!(primary.is_primary());
    assert_eq!(
        created
            .repos()
            .iter()
            .filter(|repo| repo.is_primary())
            .count(),
        1
    );
}

#[tokio::test]
async fn rescan_keeps_roles_and_primary_then_promotes_when_primary_gone() {
    let (_root, root_path, scanner, projects) = project_service_with_root();
    let api = root_path.join("api");
    let web = root_path.join("web");
    std::fs::create_dir_all(&api).unwrap();
    std::fs::create_dir_all(&web).unwrap();
    let scan = FolderScan {
        root: root_path.clone(),
        root_is_repo: false,
        repos: vec![
            detected_repo(api.clone(), true),
            detected_repo(web.clone(), true),
        ],
        has_other_files: true,
    };
    scanner.script_ok(scan.clone());
    let created = projects
        .create(new_project("Shop", root_path.clone()))
        .await
        .expect("create");
    let web_id = created
        .repos()
        .iter()
        .find(|repo| repo.name().as_str() == "web")
        .expect("web")
        .id();
    projects
        .set_repo_roles(created.id(), web_id, vec![RoleName::new("ui").unwrap()])
        .await
        .expect("roles");
    projects
        .set_primary_repo(created.id(), web_id)
        .await
        .expect("primary");
    scanner.script_ok(scan);
    let kept = projects.rescan(created.id()).await.expect("rescan");
    let web_repo = kept
        .repos()
        .iter()
        .find(|repo| repo.id() == web_id)
        .expect("kept web");
    assert!(web_repo.is_primary());
    assert_eq!(web_repo.roles()[0].as_str(), "ui");
    scanner.script_ok(FolderScan {
        root: root_path,
        root_is_repo: false,
        repos: vec![detected_repo(api, true)],
        has_other_files: true,
    });
    let remaining = projects.rescan(created.id()).await.expect("rescan gone");
    assert_eq!(remaining.repos().len(), 1);
    assert!(remaining.repos()[0].is_primary());
    assert_eq!(remaining.repos()[0].name().as_str(), "api");
}
