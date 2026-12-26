use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::Arc};

use futures_util::future::{Either, select};

use crate::{
    backend::{BackendEvent, CatalogSnapshot, flatpak, packagekit::PackageKitClient, power},
    catalog::{self, appstream, cache::compute_appstream_fingerprint, media::MediaCache},
    model::{
        AppEntry, BackendAvailability, BackendError, FlatpakScope, OfflineUpdateState, OriginKey,
    },
};

use super::{
    LiveCoordinator,
    catalog_sync::{
        CatalogCommit, configured_flatpak_remotes, finish_sync, hydrate_cached_icons,
        query_native_local_state, unpack_pk_probe,
    },
};

pub(super) async fn sync_cold_catalog(
    this: Rc<RefCell<LiveCoordinator>>,
    generation: u64,
    pk_future: impl std::future::Future<Output = Result<PackageKitClient, BackendAvailability>>,
) {
    let media = this.borrow().media.clone();
    let local_future = meridian_loop::off_thread(|| {
        let fingerprint = compute_appstream_fingerprint();
        let fp = flatpak::load_local_snapshot(false);
        let records = appstream::load_pool_records(true, fp.availability.is_available());
        (fingerprint, fp, records)
    });

    let mut pk_pin = std::pin::pin!(pk_future);
    let mut local_pin = std::pin::pin!(local_future);
    let network = power::query_network_status().await;

    let (pk_ready, local_res) = match select(pk_pin.as_mut(), local_pin.as_mut()).await {
        Either::Left((pk_probe, remaining_local)) => (Some(pk_probe), remaining_local.await),
        Either::Right((local_res, _)) => (None, local_res),
    };

    let Ok((fingerprint, fp, records)) = local_res else {
        this.borrow()
            .emit(BackendEvent::CatalogLoadFailed(BackendError::Failed(
                "Catalog worker failed".to_owned(),
            )));
        return;
    };

    let flatpak_ok = fp.availability.is_available();
    let fp_remotes = configured_flatpak_remotes(&fp.repos);

    let preview_ctx = ColdPreviewContext {
        this: &this,
        generation,
        fp: &fp,
        fp_remotes: &fp_remotes,
        media: &media,
        network_online: network.online,
    };
    let Some((pk_probe, source)) = preview_ctx
        .resolve_pk_and_source(pk_ready, pk_pin, records)
        .await
    else {
        this.borrow()
            .emit(BackendEvent::CatalogLoadFailed(BackendError::Failed(
                "Catalog merge worker failed".to_owned(),
            )));
        return;
    };

    let (pk, native_availability) = unpack_pk_probe(pk_probe);
    let native_ok = native_availability.is_available();
    let prev_native_installed = this.borrow().native_installed.clone();
    let native = query_native_local_state(pk.as_ref(), &prev_native_installed).await;
    let installed_native = native.installed.clone();
    let Ok(apps) = meridian_loop::off_thread(move || {
        let mut apps = source.finalize(
            &fp.installed,
            &fp_remotes,
            &installed_native,
            native_ok,
            flatpak_ok,
        );
        hydrate_cached_icons(&mut apps, &media);
        apps
    })
    .await
    else {
        this.borrow()
            .emit(BackendEvent::CatalogLoadFailed(BackendError::Failed(
                "Catalog merge worker failed".to_owned(),
            )));
        return;
    };

    let mut repos = fp.repos;
    repos.extend(native.repos);
    finish_sync(
        this,
        generation,
        false,
        CatalogCommit {
            pk,
            native_availability,
            flatpak_availability: fp.availability,
            fingerprint,
            apps,
            runtimes: fp.runtimes,
            repos,
            native_installed: native.installed,
            offline_state: native.offline_state,
            network_online: network.online,
            can_reuse: false,
        },
    );
}

enum ColdCatalogSource {
    Unmerged(Vec<catalog::AppStreamRecord>),
    Preview {
        apps: Vec<Arc<AppEntry>>,
        deferred_inferred: Vec<catalog::AppStreamRecord>,
    },
}

impl ColdCatalogSource {
    fn finalize(
        self,
        fp_installed: &[catalog::FlatpakInstalledState],
        fp_remotes: &[(FlatpakScope, String)],
        native_installed: &HashMap<String, catalog::NativePackageState>,
        native_ok: bool,
        flatpak_ok: bool,
    ) -> Vec<Arc<AppEntry>> {
        match self {
            Self::Unmerged(records) => catalog::merge_catalog(
                records,
                fp_installed,
                fp_remotes,
                native_installed,
                native_ok,
                flatpak_ok,
            ),
            Self::Preview {
                apps,
                deferred_inferred,
            } => reconcile_cold_preview(
                apps,
                deferred_inferred,
                fp_installed,
                native_installed,
                native_ok,
                flatpak_ok,
            ),
        }
    }
}

pub(super) fn split_cold_preview_records(
    records: Vec<catalog::AppStreamRecord>,
) -> (Vec<catalog::AppStreamRecord>, Vec<catalog::AppStreamRecord>) {
    records.into_iter().partition(|record| {
        !(record.flatpak_bundle.is_none()
            && record.native_pkgnames.is_empty()
            && !record.inferred_pkgnames.is_empty())
    })
}

pub(super) fn reconcile_cold_preview<S: std::hash::BuildHasher>(
    mut apps: Vec<Arc<AppEntry>>,
    deferred_inferred: Vec<catalog::AppStreamRecord>,
    flatpak_installed: &[catalog::FlatpakInstalledState],
    native_installed: &HashMap<String, catalog::NativePackageState, S>,
    native_ok: bool,
    flatpak_ok: bool,
) -> Vec<Arc<AppEntry>> {
    if !native_ok {
        strip_native_origins(&mut apps);
        return apps;
    }
    catalog::reconcile_installed_state(&mut apps, flatpak_installed, native_installed, flatpak_ok);
    if !deferred_inferred.is_empty() && !native_installed.is_empty() {
        let inferred =
            catalog::merge_catalog(deferred_inferred, &[], &[], native_installed, true, false);
        merge_inferred_entries(&mut apps, inferred);
    }
    apps
}

fn strip_native_origins(apps: &mut Vec<Arc<AppEntry>>) {
    apps.retain_mut(|entry_arc| {
        let has_native = entry_arc
            .origins
            .iter()
            .any(|origin| matches!(origin.key, OriginKey::Native { .. }));
        if has_native {
            Arc::make_mut(entry_arc)
                .origins
                .retain(|origin| !matches!(origin.key, OriginKey::Native { .. }));
        }
        !entry_arc.origins.is_empty()
    });
}

fn merge_inferred_entries(apps: &mut Vec<Arc<AppEntry>>, inferred: Vec<Arc<AppEntry>>) {
    if inferred.is_empty() {
        return;
    }
    let mut by_id: HashMap<String, usize> = apps
        .iter()
        .enumerate()
        .map(|(idx, entry)| (entry.id.as_str().to_ascii_lowercase(), idx))
        .collect();
    let mut appended = false;
    for incoming in inferred {
        let key = incoming.id.as_str().to_ascii_lowercase();
        if let Some(&idx) = by_id.get(&key) {
            let existing = Arc::make_mut(&mut apps[idx]);
            for origin in &incoming.origins {
                existing.merge_origin(origin.clone());
            }
        } else {
            by_id.insert(key, apps.len());
            apps.push(incoming);
            appended = true;
        }
    }
    if appended {
        apps.sort_by_cached_key(|entry| entry.name.to_lowercase());
    }
}

struct ColdPreviewContext<'a> {
    this: &'a Rc<RefCell<LiveCoordinator>>,
    generation: u64,
    fp: &'a flatpak::LocalFlatpakSnapshot,
    fp_remotes: &'a [(FlatpakScope, String)],
    media: &'a MediaCache,
    network_online: bool,
}

impl ColdPreviewContext<'_> {
    async fn resolve_pk_and_source(
        &self,
        pk_ready: Option<Result<PackageKitClient, BackendAvailability>>,
        pk_pin: std::pin::Pin<
            &mut impl std::future::Future<Output = Result<PackageKitClient, BackendAvailability>>,
        >,
        records: Vec<catalog::AppStreamRecord>,
    ) -> Option<(
        Result<PackageKitClient, BackendAvailability>,
        ColdCatalogSource,
    )> {
        if let Some(ready) = pk_ready {
            return Some((ready, ColdCatalogSource::Unmerged(records)));
        }
        // Show the catalog immediately while a cold packagekitd daemon finishes activating.
        let (preview_apps, deferred_inferred) = self.emit_preview(records).await?;
        Some((
            pk_pin.await,
            ColdCatalogSource::Preview {
                apps: preview_apps,
                deferred_inferred,
            },
        ))
    }

    async fn emit_preview(
        &self,
        records: Vec<catalog::AppStreamRecord>,
    ) -> Option<(Vec<Arc<AppEntry>>, Vec<catalog::AppStreamRecord>)> {
        let (preview_records, deferred_inferred) = split_cold_preview_records(records);
        let preview_fp = self.fp.installed.clone();
        let preview_remotes = self.fp_remotes.to_vec();
        let preview_media = self.media.clone();
        let flatpak_ok = self.fp.availability.is_available();
        let preview_apps = meridian_loop::off_thread(move || {
            let mut apps = catalog::merge_catalog(
                preview_records,
                &preview_fp,
                &preview_remotes,
                &HashMap::new(),
                true,
                flatpak_ok,
            );
            hydrate_cached_icons(&mut apps, &preview_media);
            apps
        })
        .await
        .ok()?;
        let state = self.this.borrow();
        if state.load_generation == self.generation {
            state.emit(BackendEvent::CatalogLoaded(Box::new(CatalogSnapshot {
                apps: preview_apps.clone(),
                runtimes: self.fp.runtimes.clone(),
                updates: Vec::new(),
                repos: self.fp.repos.clone(),
                native_availability: BackendAvailability::Available,
                flatpak_availability: self.fp.availability.clone(),
                offline_state: OfflineUpdateState::None,
                network_online: self.network_online,
                last_checked_epoch: state.last_checked_epoch,
            })));
        }
        Some((preview_apps, deferred_inferred))
    }
}
