//! The Prometheus and Thanos services a context runs, and whether the user may read the one set.

use groove_cluster_service::Sought;

use crate::{AppState, Continuation, Services, Spawner};

pub(crate) fn services(state: &mut AppState, spawner: &dyn Spawner, context: String) {
    if !state.cluster.names(&context) || !state.cluster.store.graphs.seek(&context) {
        return;
    }
    let paths = state.env.kubeconfig.clone();
    let set = state
        .config
        .cluster(&context)
        .and_then(|one| one.metrics.clone());
    spawner.spawn(Box::pin(async move {
        let found = groove_cluster_service::metrics_found(paths.clone(), context.clone()).await;
        let allowed = match set {
            Some(service) => {
                let asked = groove_cluster_service::may_read(paths, context.clone(), service);
                Some(asked.await.map_err(|e| e.message))
            }
            None => None,
        };
        let sought = Sought {
            services: Some(found.map_err(|e| e.message)),
            allowed,
        };
        Box::new(move |state: &mut AppState, _: &Services, _: &dyn Spawner| {
            state.cluster.store.graphs.found(&context, sought);
        }) as Continuation
    }));
}
