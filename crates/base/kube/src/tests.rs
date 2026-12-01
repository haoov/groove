mod client;
mod delete;
mod kubeconfig;
mod logs;
mod objects;
mod patch;
mod pool;
mod proxy;
mod quiet;
mod table;

use std::path::{Path, PathBuf};

pub(crate) fn pods() -> crate::Kind {
    crate::Kind {
        group: String::new(),
        version: "v1".into(),
        kind: "Pod".into(),
        plural: "pods".into(),
        namespaced: true,
        watchable: true,
        short_names: Vec::new(),
    }
}

pub(crate) fn file(dir: &Path, name: &str, yaml: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, yaml).expect("a kubeconfig written");
    path
}

/// One context named `name`, on `server`, signing in with a fixed token.
pub(crate) fn token_context(name: &str, server: &str) -> String {
    format!(
        "apiVersion: v1
kind: Config
clusters:
- name: {name}
  cluster:
    server: {server}
users:
- name: {name}
  user:
    token: not-a-real-token
contexts:
- name: {name}
  context:
    cluster: {name}
    user: {name}
    namespace: default
"
    )
}
