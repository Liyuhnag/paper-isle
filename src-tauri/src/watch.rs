// Filesystem events are hints, not a change log. Reconcile with a fresh
// snapshot after a burst rather than trying to pair platform rename events.
use crate::files::{component, document, image_mime};
use notify::{
    event::{CreateKind, ModifyKind, RemoveKind},
    Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher,
};
use std::{path::Path, time::Duration};
use tauri::ipc::Channel;
use tokio::sync::mpsc;

fn relevant(root: &Path, event: &Event) -> bool {
    if event.need_rescan() || event.paths.is_empty() {
        return true;
    }
    if matches!(event.kind, EventKind::Access(_)) {
        return false;
    }
    let file_only = matches!(
        event.kind,
        EventKind::Create(CreateKind::File)
            | EventKind::Remove(RemoveKind::File)
            | EventKind::Modify(ModifyKind::Data(_))
    );
    event.paths.iter().any(|path| {
        let Ok(relative) = path.strip_prefix(root) else {
            return false;
        };
        relative
            .iter()
            .all(|part| part.to_str().is_some_and(component))
            && (!file_only || document(path) || image_mime(path).is_some())
    })
}

pub fn start(
    root: &Path,
    id: String,
    changes: Channel<String>,
) -> notify::Result<RecommendedWatcher> {
    let (tx, mut rx) = mpsc::channel(1);
    let base = root.to_owned();
    let mut watcher = notify::recommended_watcher(move |result: notify::Result<Event>| {
        if result.as_ref().map_or(true, |event| relevant(&base, event)) {
            let _ = tx.try_send(());
        }
    })?;
    watcher.watch(root, RecursiveMode::Recursive)?;
    // Dropping the project's watcher closes the queue and releases its IPC channel.
    tauri::async_runtime::spawn(async move {
        while rx.recv().await.is_some() {
            // Wait for editors that replace files via temporary names. Keep
            // updating periodically even during a long checkout.
            let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
            loop {
                let until = deadline.min(tokio::time::Instant::now() + Duration::from_millis(300));
                match tokio::time::timeout_at(until, rx.recv()).await {
                    Ok(None) => return,
                    Ok(Some(())) if tokio::time::Instant::now() < deadline => continue,
                    _ => break,
                }
            }
            if changes.send(id.clone()).is_err() {
                break;
            }
        }
    });
    Ok(watcher)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ignores_transient_and_unrelated_file_events() {
        let root = Path::new("/project");
        let event = |name: &str, kind| Event::new(kind).add_path(root.join(name));
        for path in [
            ".git/HEAD",
            "pkg/node_modules/a/file.md",
            ".paper-isle-trash/drop.md",
            "example.rs",
        ] {
            assert!(!relevant(
                root,
                &event(path, EventKind::Create(CreateKind::File))
            ));
        }
        assert!(relevant(
            root,
            &event("子目录", EventKind::Create(CreateKind::Folder))
        ));
        assert!(relevant(
            root,
            &event("文档/介绍.md", EventKind::Remove(RemoveKind::File))
        ));
        assert!(relevant(
            root,
            &event("图片.png", EventKind::Create(CreateKind::File))
        ));
    }
}
