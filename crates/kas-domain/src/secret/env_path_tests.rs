use super::*;

fn policy(user: &[&str], agent: &[&str]) -> EnvReadPolicy {
    let user: Vec<PathBuf> = user.iter().map(PathBuf::from).collect();
    let agent: Vec<PathBuf> = agent.iter().map(PathBuf::from).collect();
    EnvReadPolicy::new(&user, &agent)
}

fn protected(policy: &EnvReadPolicy, path: &str) -> bool {
    policy.is_protected(Path::new(path))
}

#[test]
fn env_names_any_case_and_templates() {
    assert!(is_protected_env_name(".env"));
    assert!(is_protected_env_name(".ENV.Local"));
    assert!(is_protected_env_name(".env.production"));
    assert!(!is_protected_env_name(".env.example"));
    assert!(!is_protected_env_name(".ENV.SAMPLE"));
    assert!(!is_protected_env_name("env"));
    assert!(!is_protected_env_name(".envrc"));
    assert!(is_env_file_name_any_case(".Env.template"));
}

#[test]
fn unix_user_env_is_protected_and_worktree_env_is_not() {
    let p = policy(&["/home/dev/shop"], &["/data/worktrees/a1"]);
    assert!(protected(&p, "/home/dev/shop/.env"));
    assert!(protected(&p, "/home/dev/shop/api/.env.local"));
    assert!(!protected(&p, "/home/dev/shop/.env.example"));
    assert!(!protected(&p, "/home/dev/shop/README.md"));
    assert!(!protected(&p, "/data/worktrees/a1/.env"));
    assert!(!protected(&p, "/home/dev/other/.env"));
}

#[test]
fn case_insensitive_roots_and_names() {
    let p = policy(&["/Users/Dev/Shop"], &[]);
    assert!(protected(&p, "/users/dev/shop/.ENV"));
    assert!(protected(&p, "/USERS/DEV/SHOP/sub/.Env.Local"));
}

#[test]
fn windows_paths_on_any_host() {
    let p = policy(
        &[r"C:\Users\dev\shop"],
        &[r"C:\Users\dev\AppData\kas\worktrees\a1"],
    );
    assert!(protected(&p, r"c:\users\dev\shop\.env"));
    assert!(protected(&p, "C:/Users/dev/shop/api/.env.local"));
    assert!(protected(&p, r"\\?\C:\Users\dev\shop\.env"));
    assert!(!protected(
        &p,
        r"C:\Users\dev\AppData\kas\worktrees\a1\.env"
    ));
    assert!(!protected(&p, r"D:\Users\dev\shop\.env"));
}

#[test]
fn unc_roots() {
    let p = policy(&[r"\\?\UNC\server\share\shop"], &[]);
    assert!(protected(&p, r"\\server\share\shop\.env"));
    assert!(!protected(&p, r"\\other\share\shop\.env"));
}

#[test]
fn dot_dot_escapes_are_resolved() {
    let p = policy(&["/home/dev/shop"], &["/data/worktrees/a1"]);
    assert!(protected(
        &p,
        "/data/worktrees/a1/../../../home/dev/shop/.env"
    ));
    assert!(!protected(&p, "/home/dev/shop/../other/.env"));
}

#[test]
fn relative_paths_resolve_against_cwd() {
    let worktree = policy(&["/home/dev/shop"], &["/data/worktrees/a1"]);
    assert!(!protected(&worktree, ".env"));
    assert!(protected(&worktree, "../../../home/dev/shop/.env"));
    let in_place = policy(&["/home/dev/shop"], &["/home/dev/shop"]);
    assert!(protected(&in_place, ".env"));
    assert!(protected(&in_place, "/home/dev/shop/.env"));
}

#[test]
fn no_user_roots_protects_nothing() {
    let p = policy(&[], &["/data/worktrees/a1"]);
    assert!(p.is_empty());
    assert!(!protected(&p, "/home/dev/shop/.env"));
}

#[test]
fn slash_path_forms() {
    assert_eq!(
        slash_path(Path::new(r"C:\Users\dev\shop\")),
        "C:/Users/dev/shop"
    );
    assert_eq!(slash_path(Path::new(r"\\?\C:\x")), "C:/x");
    assert_eq!(slash_path(Path::new(r"\\?\UNC\srv\share")), "//srv/share");
    assert_eq!(slash_path(Path::new("/home/dev/shop/")), "/home/dev/shop");
    assert_eq!(slash_path(Path::new("/")), "/");
}
