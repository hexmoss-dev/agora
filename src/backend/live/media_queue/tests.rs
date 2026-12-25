use super::*;

#[test]
fn empty_candidates_return_empty_media_fetch_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    let cache = MediaCache::in_dir(dir.path().to_path_buf());
    let err =
        fetch_first_media(&cache, &[], MAX_ICON_BYTES).expect_err("empty candidates should fail");
    assert!(matches!(err, MediaFetchError::Empty));
}

#[test]
fn invalid_candidate_url_returns_typed_fetch_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    let cache = MediaCache::in_dir(dir.path().to_path_buf());
    let candidates = vec![("http://example.invalid/icon.png".to_owned(), false)];
    let err = fetch_first_media(&cache, &candidates, MAX_ICON_BYTES)
        .expect_err("non-https URL should fail");
    assert!(matches!(
        err,
        MediaFetchError::Fetch {
            ref url,
            source: MediaError::InvalidUrl(_),
        } if url == "http://example.invalid/icon.png"
    ));
}
